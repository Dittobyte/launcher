// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure Ceus Mod Loader metadata, ID generation, `mod.toml` / `mods.toml` / `known-code.toml` parsing & serialization,
//! and one-time migration from legacy `ceus.ini` `mods_order` / `mods_off`.
//!
//! Matches Ceus's `modloader/core/src/mt_loader.c` and `mt_manifest.c` byte for byte.

use std::collections::{HashMap, HashSet};

/// Parsed fields of a mod's `mod.toml` manifest.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub authors: String,
    pub description: String,
    pub default_off: bool,
}

/// Parsed `mods/mods.toml` keeping raw text so unknown keys, tables (e.g. `[affects]`) and comments survive edits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModsToml {
    pub order: Vec<String>,
    pub disabled: Vec<String>,
    pub raw: String,
}

/// Exact port of `id_from_name_pre` in Ceus `modloader/core/src/mt_loader.c`.
pub fn id_from_name_pre(name: &str, pre: &str) -> String {
    let mut b = String::from(pre);
    let mut dash = false;
    for &u in name.as_bytes() {
        if b.len() >= 60 {
            break;
        }
        if u.is_ascii_alphanumeric() {
            b.push((u as char).to_ascii_lowercase());
            dash = false;
        } else if !dash && b.len() > 3 {
            b.push('-');
            dash = true;
        }
    }
    let k = pre.len();
    while b.len() > k && b.ends_with('-') {
        b.pop();
    }
    if b.len() == k {
        b.push_str("data");
    }
    if !b.as_bytes().first().is_some_and(|c| c.is_ascii_lowercase()) {
        return format!("m{b}");
    }
    b
}

/// Exact port of `id_from_name` in Ceus `modloader/core/src/mt_loader.c` (`fs-...`).
pub fn id_from_name(name: &str) -> String {
    id_from_name_pre(name, "fs-")
}

/// Exact port of `mt_id_valid` in `mt_manifest.c`: 2..=64 lowercase ASCII letters, digits, `_` or `-`, starting with a letter.
pub fn valid_mod_id(id: &str) -> bool {
    let b = id.as_bytes();
    (2..=64).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// Exact port of `mt_ver_parse(..., partial=0)` in `mt_version.c`: `major.minor.patch[-pre][+build]`, no leading zeros.
pub fn valid_semver(s: &str) -> bool {
    let s = s.trim();
    let s = s.strip_prefix(['v', 'V']).unwrap_or(s);
    let s = s.split('+').next().unwrap_or("");
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    for p in parts {
        if p.is_empty() || (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if p.parse::<u64>().ok().is_none_or(|n| n > 100_000_000) {
            return false;
        }
    }
    if let Some(p) = pre {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
            return false;
        }
    }
    true
}

#[derive(Clone, Debug, PartialEq)]
enum TomlVal {
    Str(String),
    Bool(bool),
    Array(Vec<String>),
    Other,
}

fn skip_ws_and_comments(s: &[u8], mut i: usize, multiline: bool) -> usize {
    while i < s.len() {
        match s[i] {
            b' ' | b'\t' => i += 1,
            b'\r' | b'\n' if multiline => i += 1,
            b'#' => {
                while i < s.len() && s[i] != b'\n' {
                    i += 1;
                }
                if !multiline {
                    break;
                }
            }
            _ => break,
        }
    }
    i
}

fn parse_basic_string(s: &[u8], i: usize) -> Result<(String, usize), String> {
    if s.get(i..i + 3) == Some(b"\"\"\"") {
        let mut j = i + 3;
        if s.get(j) == Some(&b'\r') && s.get(j + 1) == Some(&b'\n') {
            j += 2;
        } else if s.get(j) == Some(&b'\n') {
            j += 1;
        }
        let mut out = String::new();
        while j < s.len() {
            if s.get(j..j + 3) == Some(b"\"\"\"") {
                return Ok((out, j + 3));
            }
            if s[j] == b'\\' {
                let (ch, next) = parse_escape(s, j + 1)?;
                if let Some(c) = ch {
                    out.push(c);
                }
                j = next;
            } else {
                let rest = std::str::from_utf8(&s[j..]).map_err(|_| "Invalid UTF-8 in TOML string.")?;
                let c = rest.chars().next().unwrap();
                out.push(c);
                j += c.len_utf8();
            }
        }
        return Err("Unterminated multiline string in TOML.".into());
    }
    let mut j = i + 1;
    let mut out = String::new();
    while j < s.len() {
        match s[j] {
            b'"' => return Ok((out, j + 1)),
            b'\n' | b'\r' => return Err("Unterminated string in TOML.".into()),
            b'\\' => {
                let (ch, next) = parse_escape(s, j + 1)?;
                if let Some(c) = ch {
                    out.push(c);
                }
                j = next;
            }
            _ => {
                let rest = std::str::from_utf8(&s[j..]).map_err(|_| "Invalid UTF-8 in TOML string.")?;
                let c = rest.chars().next().unwrap();
                out.push(c);
                j += c.len_utf8();
            }
        }
    }
    Err("Unterminated string in TOML.".into())
}

fn parse_escape(s: &[u8], i: usize) -> Result<(Option<char>, usize), String> {
    let Some(&b) = s.get(i) else {
        return Err("Incomplete escape in TOML string.".into());
    };
    match b {
        b'n' => Ok((Some('\n'), i + 1)),
        b'r' => Ok((Some('\r'), i + 1)),
        b't' => Ok((Some('\t'), i + 1)),
        b'\\' => Ok((Some('\\'), i + 1)),
        b'"' => Ok((Some('"'), i + 1)),
        b'b' => Ok((Some('\u{0008}'), i + 1)),
        b'f' => Ok((Some('\u{000C}'), i + 1)),
        b'u' | b'U' => {
            let n = if b == b'u' { 4 } else { 8 };
            let hex = s
                .get(i + 1..i + 1 + n)
                .and_then(|b| std::str::from_utf8(b).ok())
                .ok_or("Invalid unicode escape in TOML.")?;
            let code = u32::from_str_radix(hex, 16).map_err(|_| "Invalid unicode escape in TOML.")?;
            let ch = char::from_u32(code).ok_or("Invalid unicode scalar in TOML.")?;
            Ok((Some(ch), i + 1 + n))
        }
        b' ' | b'\t' | b'\r' | b'\n' => {
            let mut j = i;
            while j < s.len() && matches!(s[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            Ok((None, j))
        }
        _ => Err("Unknown escape sequence in TOML.".into()),
    }
}

fn parse_literal_string(s: &[u8], i: usize) -> Result<(String, usize), String> {
    if s.get(i..i + 3) == Some(b"'''") {
        let mut j = i + 3;
        if s.get(j) == Some(&b'\r') && s.get(j + 1) == Some(&b'\n') {
            j += 2;
        } else if s.get(j) == Some(&b'\n') {
            j += 1;
        }
        let start = j;
        while j + 2 < s.len() {
            if &s[j..j + 3] == b"'''" {
                let text = std::str::from_utf8(&s[start..j]).map_err(|_| "Invalid UTF-8 in TOML.")?;
                return Ok((text.to_string(), j + 3));
            }
            j += 1;
        }
        return Err("Unterminated multiline literal string in TOML.".into());
    }
    let start = i + 1;
    let mut j = start;
    while j < s.len() {
        if s[j] == b'\'' {
            let text = std::str::from_utf8(&s[start..j]).map_err(|_| "Invalid UTF-8 in TOML.")?;
            return Ok((text.to_string(), j + 1));
        }
        if matches!(s[j], b'\n' | b'\r') {
            return Err("Unterminated literal string in TOML.".into());
        }
        j += 1;
    }
    Err("Unterminated literal string in TOML.".into())
}

fn parse_key(s: &[u8], i: usize) -> Result<(String, usize), String> {
    match s.get(i) {
        Some(b'"') => parse_basic_string(s, i),
        Some(b'\'') => parse_literal_string(s, i),
        Some(_) => {
            let mut j = i;
            while j < s.len() && (s[j].is_ascii_alphanumeric() || s[j] == b'_' || s[j] == b'-') {
                j += 1;
            }
            if j == i {
                return Err("Expected key in TOML.".into());
            }
            Ok((String::from_utf8_lossy(&s[i..j]).into_owned(), j))
        }
        None => Err("Unexpected end of TOML.".into()),
    }
}

fn parse_value(s: &[u8], i: usize) -> Result<(TomlVal, usize), String> {
    let i = skip_ws_and_comments(s, i, false);
    match s.get(i) {
        Some(b'"') => {
            let (v, next) = parse_basic_string(s, i)?;
            Ok((TomlVal::Str(v), next))
        }
        Some(b'\'') => {
            let (v, next) = parse_literal_string(s, i)?;
            Ok((TomlVal::Str(v), next))
        }
        Some(b'[') => {
            let mut j = i + 1;
            let mut items = Vec::new();
            let mut all_strings = true;
            loop {
                j = skip_ws_and_comments(s, j, true);
                if j >= s.len() {
                    return Err("Unterminated array in TOML.".into());
                }
                if s[j] == b']' {
                    j += 1;
                    break;
                }
                let (val, next) = parse_value(s, j)?;
                if let TomlVal::Str(st) = val {
                    items.push(st);
                } else {
                    all_strings = false;
                }
                j = skip_ws_and_comments(s, next, true);
                if s.get(j) == Some(&b',') {
                    j += 1;
                } else if s.get(j) == Some(&b']') {
                    j += 1;
                    break;
                } else {
                    return Err("Expected ',' or ']' in TOML array.".into());
                }
            }
            Ok((if all_strings { TomlVal::Array(items) } else { TomlVal::Other }, j))
        }
        Some(b'{') => {
            // Skip inline table cleanly
            let mut j = i + 1;
            let mut depth = 1usize;
            while j < s.len() && depth > 0 {
                match s[j] {
                    b'"' => j = parse_basic_string(s, j)?.1,
                    b'\'' => j = parse_literal_string(s, j)?.1,
                    b'{' => {
                        depth += 1;
                        j += 1;
                    }
                    b'}' => {
                        depth -= 1;
                        j += 1;
                    }
                    _ => j += 1,
                }
            }
            Ok((TomlVal::Other, j))
        }
        Some(_) => {
            let mut j = i;
            while j < s.len() && !matches!(s[j], b'\n' | b'\r' | b'#' | b',' | b']') {
                j += 1;
            }
            let raw = std::str::from_utf8(&s[i..j]).map_err(|_| "Invalid UTF-8 in TOML.")?.trim();
            if raw == "true" {
                Ok((TomlVal::Bool(true), j))
            } else if raw == "false" {
                Ok((TomlVal::Bool(false), j))
            } else if raw.is_empty() {
                Err("Missing value in TOML.".into())
            } else {
                Ok((TomlVal::Other, j))
            }
        }
        None => Err("Missing value in TOML.".into()),
    }
}

/// Parses a TOML document into `(section_name -> key -> TomlVal)` for top-level (`""`) and `[section]` tables.
fn parse_toml_tables(text: &str) -> Result<HashMap<String, HashMap<String, TomlVal>>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let b = text.as_bytes();
    let mut i = 0;
    let mut section = String::new();
    let mut tables: HashMap<String, HashMap<String, TomlVal>> = HashMap::new();
    while i < b.len() {
        i = skip_ws_and_comments(b, i, true);
        if i >= b.len() {
            break;
        }
        if b[i] == b'[' {
            let array_tbl = b.get(i + 1) == Some(&b'[');
            let mut j = i + if array_tbl { 2 } else { 1 };
            let start = j;
            while j < b.len() && b[j] != b']' && b[j] != b'\n' {
                j += 1;
            }
            if j >= b.len() || b[j] != b']' {
                return Err("Unterminated section header in TOML.".into());
            }
            let name = String::from_utf8_lossy(&b[start..j]).trim().to_string();
            j += 1;
            if array_tbl {
                if b.get(j) != Some(&b']') {
                    return Err("Unterminated [[table]] header in TOML.".into());
                }
                j += 1;
            }
            section = if array_tbl { format!("[[{name}]]") } else { name };
            i = j;
            continue;
        }
        let (key, next) = parse_key(b, i)?;
        let eq = skip_ws_and_comments(b, next, false);
        if b.get(eq) != Some(&b'=') {
            return Err(format!("Expected '=' after key '{key}' in TOML."));
        }
        let (val, end) = parse_value(b, eq + 1)?;
        tables.entry(section.clone()).or_default().insert(key, val);
        i = end;
    }
    Ok(tables)
}

/// Parses and validates a mod's `mod.toml` according to `mt_manifest.c` rules.
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let tables = parse_toml_tables(text)?;
    let root = tables.get("").ok_or("mod.toml has no id.")?;
    let id = match root.get("id") {
        Some(TomlVal::Str(s)) => s.clone(),
        _ => return Err("mod.toml has no id.".into()),
    };
    if !valid_mod_id(&id) {
        return Err(format!(
            "The id '{id}' must be 2-64 lowercase letters, digits, '_' or '-', starting with a letter."
        ));
    }
    let version = match root.get("version") {
        Some(TomlVal::Str(s)) if valid_semver(s) => s.clone(),
        Some(TomlVal::Str(s)) => return Err(format!("The version must be a semantic version like 1.0.0 (it is '{s}').")),
        _ => return Err("mod.toml has no valid version.".into()),
    };
    let name = match root.get("name") {
        Some(TomlVal::Str(s)) if !s.is_empty() => s.clone(),
        _ => id.clone(),
    };
    let authors = match root.get("authors") {
        Some(TomlVal::Str(s)) => s.clone(),
        Some(TomlVal::Array(v)) => v.join(", "),
        None => String::new(),
        _ => return Err("'authors' in mod.toml must be a string or list of strings.".into()),
    };
    let description = match root.get("description") {
        Some(TomlVal::Str(s)) => s.clone(),
        _ => String::new(),
    };
    let default_off = match root.get("enabled") {
        Some(TomlVal::Bool(b)) => !b,
        None => false,
        _ => return Err("'enabled' in mod.toml must be true or false.".into()),
    };
    Ok(Manifest { id, name, version, authors, description, default_off })
}

/// Parses `mods/mods.toml`, tolerating a malformed file by starting empty (matching `mt_loader.c` `read_list`).
pub fn parse_mods_toml(text: &str) -> ModsToml {
    let mut out = ModsToml { raw: text.to_string(), ..Default::default() };
    let Ok(tables) = parse_toml_tables(text) else {
        return out;
    };
    if let Some(root) = tables.get("") {
        if let Some(TomlVal::Array(arr)) = root.get("order") {
            for s in arr {
                if !out.order.contains(s) {
                    out.order.push(s.clone());
                }
            }
        }
        if let Some(TomlVal::Array(arr)) = root.get("disabled") {
            for s in arr {
                if !out.disabled.contains(s) {
                    out.disabled.push(s.clone());
                }
            }
        }
    }
    out
}

/// Parses `mods/.loader/known-code.toml` (`[code]` table: `id = "sha256"`).
pub fn parse_known_code(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(tables) = parse_toml_tables(text) else {
        return map;
    };
    if let Some(code) = tables.get("code") {
        for (k, v) in code {
            if let TomlVal::Str(sha) = v {
                map.insert(k.clone(), sha.clone());
            }
        }
    }
    map
}

fn quote_toml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn format_array(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| quote_toml(s)).collect::<Vec<_>>().join(", "))
}

/// Serializes `ModsToml` while preserving existing comments, unknown top-level keys, and tables like `[affects]`.
pub fn format_mods_toml(toml: &ModsToml) -> String {
    let order_line = format!("order = {}\n", format_array(&toml.order));
    let disabled_line = format!("disabled = {}\n", format_array(&toml.disabled));

    if toml.raw.trim().is_empty() {
        return format!(
            "# Ceus Mod Loader: the order mods load in (first loads first; where two mods change the same thing, the later one wins)\n\
             # and the mods switched off. The game's Mods page keeps this file too; changes take effect at the next start.\n\
             {order_line}{disabled_line}"
        );
    }

    // Keep all top-level comments and unknown keys, plus all [tables], replacing only top-level `order` and `disabled`.
    let mut kept_top = Vec::new();
    let mut rest = Vec::new();
    let mut in_table = false;
    let mut skipping_multiline_array = false;
    for raw_line in toml.raw.split_inclusive('\n') {
        let trimmed = raw_line.trim();
        if skipping_multiline_array {
            if trimmed.contains(']') {
                skipping_multiline_array = false;
            }
            continue;
        }
        if !in_table && trimmed.starts_with('[') {
            in_table = true;
        }
        if in_table {
            rest.push(raw_line);
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            if matches!(k.trim(), "order" | "disabled") {
                let val = v.split('#').next().unwrap_or("").trim();
                if val.starts_with('[') && !val.contains(']') {
                    skipping_multiline_array = true;
                }
                continue;
            }
        }
        kept_top.push(raw_line);
    }

    let mut out = String::new();
    for line in kept_top {
        out.push_str(line);
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&order_line);
    out.push_str(&disabled_line);
    if !rest.is_empty() {
        if !rest[0].trim().is_empty() {
            out.push('\n');
        }
        for line in rest {
            out.push_str(line);
        }
    }
    out
}

pub fn ini_has_legacy_mod_keys(ini: &str) -> bool {
    ini.lines()
        .filter_map(|l| l.split_once('='))
        .any(|(k, _)| matches!(k.trim(), "mods_order" | "mods_off"))
}

pub fn ini_legacy_keys(ini: &str) -> (Vec<String>, Vec<String>) {
    let parse_key = |key: &str| -> Vec<String> {
        ini.lines()
            .rev()
            .filter_map(|l| l.split_once('='))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| {
                v.trim()
                    .split('|')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    (parse_key("mods_order"), parse_key("mods_off"))
}

pub fn strip_legacy_mod_keys(ini: &str) -> String {
    ini.split_inclusive('\n')
        .filter(|line| {
            !line
                .split_once('=')
                .is_some_and(|(k, _)| matches!(k.trim(), "mods_order" | "mods_off"))
        })
        .collect()
}

/// Merges legacy `ceus.ini` `mods_order` (first = winner) and `mods_off` into `mods.toml` (later = winner),
/// adding only what `mods.toml` does not already know.
pub fn merge_legacy_into_mods_toml(
    toml: &mut ModsToml,
    legacy_order: &[String],
    legacy_off: &[String],
    source_to_id: &HashMap<String, String>,
) {
    let known: HashSet<String> = toml.order.iter().chain(&toml.disabled).cloned().collect();
    let resolve = |source: &str| -> String {
        source_to_id
            .get(source)
            .cloned()
            .unwrap_or_else(|| id_from_name(source))
    };

    // ceus.ini had first = highest priority; mods.toml has later = winner, so reverse legacy_order.
    let mut to_prepend = Vec::new();
    for source in legacy_order.iter().rev() {
        let id = resolve(source);
        if !toml.order.contains(&id) && !to_prepend.contains(&id) {
            to_prepend.push(id);
        }
    }
    if !to_prepend.is_empty() {
        to_prepend.extend(std::mem::take(&mut toml.order));
        toml.order = to_prepend;
    }

    for source in legacy_off {
        let id = resolve(source);
        if !known.contains(&id) && !toml.disabled.contains(&id) {
            toml.disabled.push(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_from_name_matches_mt_loader_rules_for_odd_names() {
        // Basic, capitals, spaces
        assert_eq!(id_from_name("Extra colours"), "fs-extra-colours");
        assert_eq!(id_from_name("  CAPITALS   AND   Spaces  "), "fs-capitals-and-spaces");
        // Umlauts and non-ASCII bytes (C isalnum treats non-ASCII UTF-8 bytes as non-alnum)
        assert_eq!(id_from_name("Über Mod"), "fs-ber-mod");
        assert_eq!(id_from_name("Größe"), "fs-gr-e");
        assert_eq!(id_from_name("Tradução PT-BR"), "fs-tradu-o-pt-br");
        assert_eq!(id_from_name("üäö!!!"), "fs-data");
        // Very long names truncate at 60 bytes and strip trailing '-'
        let long = format!("{}-tail", "A".repeat(80));
        let id = id_from_name(&long);
        assert_eq!(id.len(), 60);
        assert!(id.starts_with("fs-aaa"));
        let dash_at_end = format!("{}---", "a".repeat(56));
        let id2 = id_from_name(&dash_at_end);
        assert_eq!(id2, format!("fs-{}", "a".repeat(56)));
        assert!(!id2.ends_with('-'));
        // Two different folder names producing the same id
        assert_eq!(id_from_name("My Mod"), id_from_name("My_Mod"));
        assert_eq!(id_from_name("My Mod"), "fs-my-mod");
        // Broken manifest prefix "" prepends 'm' when starting with a digit
        assert_eq!(id_from_name_pre("123-mod", ""), "m123mod");
    }

    #[test]
    fn manifest_parses_valid_and_rejects_invalid() {
        let m = parse_manifest(
            r#"
id = "lucky_charm"
name = "Lucky Charm"
version = "1.2.3"
authors = ["Alice", "Bob"]
description = "More shiny rolls."
enabled = false
[hooks]
"#,
        )
        .unwrap();
        assert_eq!(m.id, "lucky_charm");
        assert_eq!(m.name, "Lucky Charm");
        assert_eq!(m.version, "1.2.3");
        assert_eq!(m.authors, "Alice, Bob");
        assert_eq!(m.description, "More shiny rolls.");
        assert!(m.default_off);

        assert!(parse_manifest("id = \"BadID\"\nversion = \"1.0.0\"\n").is_err());
        assert!(parse_manifest("id = \"ok_id\"\nversion = \"01.0.0\"\n").is_err());
        assert!(parse_manifest("id = \"a\"\nversion = \"1.0.0\"\n").is_err());
    }

    #[test]
    fn mods_toml_roundtrip_preserves_comments_and_other_tables() {
        let src = "# Player note\ncustom = \"keep\"\norder = [\"a\"]\ndisabled = []\n\n[affects]\n\"fs-tex\" = \"visual\"\n";
        let mut parsed = parse_mods_toml(src);
        assert_eq!(parsed.order, ["a"]);
        parsed.order = vec!["b".into(), "a".into()];
        parsed.disabled = vec!["b".into()];
        let out = format_mods_toml(&parsed);
        assert!(out.contains("# Player note"));
        assert!(out.contains("custom = \"keep\""));
        assert!(out.contains("[affects]\n\"fs-tex\" = \"visual\""));
        let again = parse_mods_toml(&out);
        assert_eq!(again.order, ["b", "a"]);
        assert_eq!(again.disabled, ["b"]);
    }

    #[test]
    fn legacy_migration_reverses_order_keeps_disabled_and_respects_existing_mods_toml() {
        let mut fresh = ModsToml::default();
        let map = HashMap::from([("Custom".into(), "custom_mod".into())]);
        merge_legacy_into_mods_toml(
            &mut fresh,
            &["Custom".into(), "Textures".into(), "Old".into()],
            &["Textures".into()],
            &map,
        );
        // Custom won in ceus.ini (first), so Custom is LAST in mods.toml (later wins)
        assert_eq!(fresh.order, ["fs-old", "fs-textures", "custom_mod"]);
        assert_eq!(fresh.disabled, ["fs-textures"]);

        // If mods.toml already knows "fs-textures" (player re-enabled it in-game), migration does not disable it again
        let mut existing = parse_mods_toml("order = [\"fs-textures\", \"custom_mod\"]\ndisabled = []\n");
        merge_legacy_into_mods_toml(
            &mut existing,
            &["Custom".into(), "Textures".into(), "NewLegacy".into()],
            &["Textures".into(), "NewLegacy".into()],
            &map,
        );
        assert_eq!(existing.order, ["fs-newlegacy", "fs-textures", "custom_mod"]);
        assert_eq!(existing.disabled, ["fs-newlegacy"]);
    }
}
