// SPDX-License-Identifier: GPL-3.0-or-later
//! The games that run on this PC, found by name however they were started, and the one thing only one of them may have: the shader
//! translator.
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

/// The game itself (single-player and a new world's opening) and the co-op game. The co-op server draws nothing.
const GAMES: [&str; 2] = ["pkp", "recompia-world"];

/// The names of every process on this PC, lower-case, without folder and `.exe`. Empty when the system does not say.
fn names() -> Vec<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("tasklist").args(["/FO", "CSV", "/NH"]).creation_flags(0x0800_0000).output(); // CREATE_NO_WINDOW
        out.map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(tasklist_name).collect()).unwrap_or_default()
    }
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("ps").args(["-axwwo", "comm="]).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| Some(l.trim().rsplit('/').next()?.to_lowercase())).collect())
            .unwrap_or_default()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        // a game that has ended stays listed until its parent asks for the result; its command line is empty then
        let alive = |p: &Path| std::fs::read(p.join("cmdline")).is_ok_and(|c| !c.is_empty());
        std::fs::read_dir("/proc")
            .map(|rd| {
                rd.flatten()
                    .filter(|e| alive(&e.path()))
                    .filter_map(|e| Some(std::fs::read_to_string(e.path().join("comm")).ok()?.trim().to_lowercase()))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// `"pkp.exe","1234","Console","1","2,345,678 K"` -> `pkp`
#[cfg(windows)]
fn tasklist_name(line: &str) -> Option<String> {
    let name = line.strip_prefix('"')?.split('"').next()?.to_lowercase();
    Some(name.strip_suffix(".exe").unwrap_or(&name).to_string())
}

/// True while a process of this name (without `.exe`) runs.
pub fn running(name: &str) -> bool {
    names().iter().any(|n| n == name)
}

/// The game in `names` that may have the translator already.
fn holder(names: &[String]) -> Option<&'static str> {
    GAMES.into_iter().find(|g| names.iter().any(|n| n == g))
}

/// Gives the game `cmd` starts the shader translator, so that it translates a shader the cache lacks when it first uses it instead of
/// leaving its draws out (#1574). Every start of a game with a window comes here. Only one game at a time has it: the runtime
/// translates through files named after the shader in one folder of the cache (`shader_cache/translate_now`), so two games that meet
/// the same shader together would cut off or delete each other's. A game that starts beside another one goes without for its whole run.
/// Hold the result until `cmd` was spawned, then drop it before taking any other lock: the next start looks for the process of this one.
#[must_use]
pub fn give_translator(cmd: &mut Command, game_dir: &Path) -> MutexGuard<'static, ()> {
    static START: Mutex<()> = Mutex::new(());
    let turn = START.lock().unwrap_or_else(|e| e.into_inner());
    let other = holder(&names());
    if let Some(other) = other {
        diagnostic!("shaders: {other} runs already, so the game started now does not translate missing shaders itself");
    }
    match crate::play_run::shader_translator(game_dir).filter(|_| other.is_none()) {
        Some(t) => cmd.env("NXRT_NVN_TRANSLATOR", t),
        None => cmd.env_remove("NXRT_NVN_TRANSLATOR"),
    };
    turn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_running_game_keeps_the_translator_from_the_next_one() {
        let of = |names: &[&str]| holder(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["explorer", "recompia", "recompia-server"]), None, "the launcher and the server do not translate");
        assert_eq!(of(&["recompia-server", "recompia-world"]), Some("recompia-world"), "single-player beside co-op, or a second player");
        assert_eq!(of(&["pkp", "explorer"]), Some("pkp"), "co-op beside single-player or a new world's opening");
    }

    #[cfg(windows)]
    #[test]
    fn process_names_come_from_the_task_list() {
        assert_eq!(tasklist_name(r#""Recompia-World.exe","1234","Console","1","2,345,678 K""#).as_deref(), Some("recompia-world"));
        assert_eq!(tasklist_name("INFO: No tasks are running"), None);
        assert!(running(&std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().to_lowercase()), "this test is found");
    }
}
