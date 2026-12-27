// SPDX-License-Identifier: GPL-3.0-or-later
//! What the co-op logs say about other people, cut out of a bundle: their names and ids, the world's name, server ids, connection tokens
//! and other accounts' folders. This PC does not know the other players, so their names are first gathered from the places the game
//! writes them to (`People::of`), over all files of the bundle, and then cut out of every file (`People::cut`): the same player is
//! `[player 2]` everywhere, so a log still tells who did what.

use std::collections::HashMap;

use crate::logbundle::{by_runs, GENERIC_USERS};

/// Shorter names in Latin letters are cut only where they stand in quotes: as plain words they would take ordinary words with them.
const MIN_WORD: usize = 3;
/// What the game calls a player without a name: nobody's name, and a word the logs use.
const NO_NAMES: [&str; 3] = ["", "Player", "?"];

#[derive(Default)]
pub struct People {
    /// (name, what stands in for it), longest first.
    names: Vec<(String, String)>,
    worlds: Vec<String>,
    /// A 32-digit id, or its first 8 digits, lower case -> what stands in for it.
    uids: HashMap<String, String>,
}

fn is_hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The text after `key` in `line` up to the closing quote (one that no letter follows, so `D'Arc` stays whole).
fn quoted<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = &line[line.find(key)? + key.len()..];
    until_quote(rest)
}

fn until_quote(rest: &str) -> Option<&str> {
    rest.char_indices().find(|(i, c)| *c == '\'' && !rest[i + 1..].starts_with(|n: char| n.is_alphanumeric())).map(|(i, _)| &rest[..i])
}

/// `<name> <8 digits>` at the end of `head`, the name after the last `: ` or `kicks `.
fn name_before_short_id(head: &str) -> Option<&str> {
    let (front, id) = head.trim_end().rsplit_once(' ')?;
    if !is_hex(id, 8) {
        return None;
    }
    let at = [front.rfind(": ").map(|i| i + 2), front.rfind(" kicks ").map(|i| i + 7)].into_iter().flatten().max()?;
    Some(&front[at..])
}

impl People {
    pub fn of<'a>(texts: impl Iterator<Item = &'a str>) -> People {
        let (mut names, mut worlds, mut ids): (Vec<String>, Vec<String>, Vec<String>) = Default::default();
        let mut name = |n: &str| {
            if !NO_NAMES.contains(&n) && n.len() <= 64 && !names.iter().any(|have| have == n) {
                names.push(n.to_string());
            }
        };
        for line in texts.flat_map(str::lines) {
            let mut at = 0;
            for run in line.split(|c: char| !c.is_ascii_alphanumeric()) {
                let start = at;
                at += run.len() + line[at + run.len()..].chars().next().map_or(0, char::len_utf8);
                if !is_hex(run, 32) {
                    continue;
                }
                let id = run.to_ascii_lowercase();
                if !ids.contains(&id) {
                    ids.push(id);
                }
                if let Some(n) = line[start + 32..].strip_prefix(" '").and_then(until_quote) {
                    name(n);
                }
                if let Some(head) = line[..start].strip_suffix(" (UUID ") {
                    name(&head[head.rfind(": ").map_or(0, |i| i + 2)..]);
                }
            }
            for key in ["player '", "player='", "player as '", "joined as '", "chose the name '", "chosen name '", "character name '", "(was '", "identity '", "profile's '", "nickname '", "nickname='"] {
                quoted(line, key).into_iter().for_each(&mut name);
            }
            if line.contains("UUID") || line.contains("identity of slot") {
                quoted(line, "name '").into_iter().for_each(&mut name);
            }
            for (i, _) in line.match_indices("slot ") {
                let rest = line[i + 5..].trim_start_matches(|c: char| c.is_ascii_digit());
                rest.strip_prefix(" '").and_then(until_quote).into_iter().for_each(&mut name);
                if line.contains("logs: gather") {
                    rest.strip_prefix(" (").and_then(|r| r.split(')').next()).into_iter().for_each(&mut name);
                }
            }
            if let Some((_, rest)) = line.split_once("server: join of ") {
                rest.split_once(" from ").map(|(n, _)| n).into_iter().for_each(&mut name);
            }
            if let Some((_, rest)) = line.split_once("Link Play host ") {
                rest.split_once(" (").and_then(|(_, r)| r.rsplit_once(", ")).map(|(n, _)| n).into_iter().for_each(&mut name);
            }
            for tail in [" left slot ", " did not come back", " from slot "] {
                line.find(tail).and_then(|i| name_before_short_id(&line[..i])).into_iter().for_each(&mut name);
            }
            if let Some(list) = line.split_once(": asking ").and_then(|(_, r)| r.split_once(" players (")) {
                list.1.trim_end().trim_end_matches(')').split(", ").for_each(&mut name);
            }
            for key in ["world-servers\\", "world-servers/"] {
                if let Some(i) = line.find(key) {
                    let w = line[i + key.len()..].trim_start_matches('\\').split(['\\', '/', '"', '\'']).next().unwrap_or("");
                    if !w.is_empty() && w.len() <= 64 && !worlds.iter().any(|have| have == w) {
                        worlds.push(w.to_string());
                    }
                }
            }
        }
        let mut names: Vec<(String, String)> = names.into_iter().enumerate().map(|(i, n)| (n, format!("[player {}]", i + 1))).collect();
        names.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
        let uids = ids
            .iter()
            .enumerate()
            .flat_map(|(i, id)| [id.clone(), id[..8].to_string()].map(|k| (k, format!("[uid {}]", i + 1))))
            .collect();
        People { names, worlds, uids }
    }

    pub fn cut(&self, text: &str) -> String {
        let mut s = text.to_string();
        for key in ["world-servers\\\\", "world-servers\\", "world-servers/"] {
            s = cut_after(&s, key, |c| matches!(c, '\\' | '/' | '"' | '\'' | '\r' | '\n'), |_| true, "[world]");
        }
        for key in ["Users\\\\", "Users\\", "Users/", "/home/"] {
            s = cut_after(&s, key, |c| matches!(c, '\\' | '/' | '"' | '\'' | '\r' | '\n' | ' '), |u| !GENERIC_USERS.iter().any(|g| g.eq_ignore_ascii_case(u)) && u != "Public", "[user]");
        }
        s = cut_after(&s, "server id '", |c| matches!(c, '\'' | '\n'), |_| true, "[server]");
        s = cut_after(&s, "starting '", |c| matches!(c, '\'' | '\n'), |_| true, "[world]");
        s = cut_after(&s, "token ", |c| !c.is_ascii_hexdigit(), |t| t.len() == 16, "[removed]");
        s = cut_after(&s, "town name: \"", |c| matches!(c, '"' | '\n'), |_| true, "[town]");
        // a server typed as a host name; addresses in numbers are gone already (logbundle.rs)
        for key in ["connecting to ", "connecting via relay ", "ldn: relay ", "relay at "] {
            s = cut_after(&s, key, char::is_whitespace, is_host, "[host]");
        }
        for w in &self.worlds {
            s = s.replace(&format!("'{w}'"), "'[world]'");
        }
        for (name, with) in &self.names {
            s = s.replace(&format!("'{name}'"), &format!("'{with}'"));
            // two letters of Chinese or Japanese are a whole name, and no ordinary word of a log
            if (name.chars().count() >= MIN_WORD || !name.is_ascii()) && !name.bytes().all(|b| b.is_ascii_digit()) {
                s = replace_word(&s, name, with);
            }
        }
        by_runs(&s, |c| c.is_ascii_alphanumeric() || c == '-', |run, out| {
            if run.len() == 36 && run.split('-').map(str::len).eq([8, 4, 4, 4, 12]) && run.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit()) {
                return out.push_str("[uid]");
            }
            for (i, part) in run.split('-').enumerate() {
                if i > 0 {
                    out.push('-');
                }
                let known = matches!(part.len(), 8 | 32).then(|| self.uids.get(&part.to_ascii_lowercase())).flatten();
                out.push_str(known.map_or(if is_hex(part, 32) { "[uid]" } else { part }, String::as_str));
            }
        })
    }
}

/// `name.domain`, a port aside.
fn is_host(value: &str) -> bool {
    let name = value.trim_end_matches([':', '.', ',']).split(':').next().unwrap_or("");
    name.contains('.') && name.bytes().any(|b| b.is_ascii_alphabetic()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// `hay` with what follows each `key`, up to a character `end` takes, replaced by `with` when `wanted` says so. Something already cut
/// out (`[...`) or empty stays.
fn cut_after(hay: &str, key: &str, end: impl Fn(char) -> bool, wanted: impl Fn(&str) -> bool, with: &str) -> String {
    let mut out = String::with_capacity(hay.len());
    let mut rest = hay;
    while let Some(i) = rest.find(key) {
        let (head, tail) = rest.split_at(i + key.len());
        out.push_str(head);
        let n = tail.find(&end).unwrap_or(tail.len());
        let value = &tail[..n];
        out.push_str(if value.is_empty() || value.starts_with('[') || !wanted(value) { value } else { with });
        rest = &tail[n..];
    }
    out.push_str(rest);
    out
}

/// `hay` with `word` replaced where no letter or digit touches it, case kept in mind (a player called "Host" leaves "host" alone).
fn replace_word(hay: &str, word: &str, with: &str) -> String {
    let touches = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut out = String::with_capacity(hay.len());
    let mut at = 0;
    for (i, _) in hay.match_indices(word) {
        let end = i + word.len();
        if i < at || touches(hay[..i].chars().next_back()) || touches(hay[end..].chars().next()) {
            continue;
        }
        out.push_str(&hay[at..i]);
        out.push_str(with);
        at = end;
    }
    out.push_str(&hay[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "00112233445566778899aabbccddeeff";
    const B: &str = "ffeeddccbbaa99887766554433221100";

    fn cut(text: &str) -> String {
        People::of([text].into_iter()).cut(text)
    }

    #[test]
    fn a_player_is_the_same_player_in_every_file() {
        let server = format!("server: Misty Rose (UUID {A}) joined slot 1 from x\nserver: Misty Rose 00112233 left slot 1 after 3 s\nrecords: {B} 'Bo': bag kept");
        let client = "terminal: slot 2 'Bo' waves at player='Misty Rose', uuid=ffeeddcc; Bo and Bob";
        let people = People::of([server.as_str(), client].into_iter());
        assert_eq!(
            people.cut(&server),
            "server: [player 1] (UUID [uid 1]) joined slot 1 from x\nserver: [player 1] [uid 1] left slot 1 after 3 s\nrecords: [uid 2] '[player 2]': bag kept"
        );
        assert_eq!(people.cut(client), "terminal: slot 2 '[player 2]' waves at player='[player 1]', uuid=[uid 2]; Bo and Bob");
    }

    #[test]
    fn names_from_a_log_whose_start_is_missing() {
        assert_eq!(cut("server: Brock 01234567 did not come back within 60 s; Brock is out"), "server: [player 1] 01234567 did not come back within 60 s; [player 1] is out");
        assert_eq!(cut("server: console kicks Brock 01234567 from slot 2 (x)"), "server: console kicks [player 1] 01234567 from slot 2 (x)");
        assert_eq!(cut("logs: gather 1 starts: asking 2 players (Ash K, D'Arc)\nD'Arc"), "logs: gather 1 starts: asking 2 players ([player 1], [player 2])\n[player 2]");
        assert_eq!(cut("actions: intent 4 talk from slot 1 'D'Arc' refused"), "actions: intent 4 talk from slot 1 '[player 1]' refused");
    }

    #[test]
    fn short_names_new_names_host_names_and_the_town() {
        assert_eq!(cut(&format!("server: 小明 (UUID {A}) joined slot 1\nbodies: seated for 小明 (slot 1)")), "server: [player 1] (UUID [uid 1]) joined slot 1\nbodies: seated for [player 1] (slot 1)");
        assert_eq!(cut("title: the player chose the name 'Brock'\nrecords: Brock"), "title: the player chose the name '[player 1]'\nrecords: [player 1]");
        assert_eq!(cut("server: join of Brock from [ip]:5 refused"), "server: join of [player 1] from [ip]:5 refused");
        assert_eq!(cut("terminal: connecting to home.example.org:47610\nldn: relay error 3: x.y"), "terminal: connecting to [host]\nldn: relay error 3: x.y");
        assert_eq!(cut("town name: \"Our Town\", language 1"), "town name: \"[town]\", language 1");
    }

    #[test]
    fn worlds_ids_tokens_and_other_accounts_go_and_the_rest_stays() {
        assert_eq!(cut("D:\\x\\world-servers\\Our Island\\world-server\\server.log, starting 'Our Island'; 'Our Island'"), "D:\\x\\world-servers\\[world]\\world-server\\server.log, starting '[world]'; '[world]'");
        assert_eq!(cut("via relay x (server id 'world-ab12', token 0123456789abcdef, hello)"), "via relay x (server id '[server]', token [removed], hello)");
        assert_eq!(cut("C:\\Users\\Someone\\a /home/someone/b /home/deck/c Z:\\Users\\Public\\d"), "C:\\Users\\[user]\\a /home/[user]/b /home/deck/c Z:\\Users\\Public\\d");
        assert_eq!(cut(&format!("id {A} 123e4567-e89b-42d3-a456-426614174000")), "id [uid 1] [uid]");
        for keep in ["player 'Player' x", "[  12.3 I t1 main] gfx: name 'Layout' slot 3 (free) token 12", "session 0011aabb at 0x7100883194", ""] {
            assert_eq!(cut(keep), keep);
        }
    }
}
