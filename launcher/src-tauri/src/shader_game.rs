// SPDX-License-Identifier: GPL-3.0-or-later
//! Which game version a shader cache was made from. New game files can replace the old ones in the same folder (a .nup is always
//! unpacked to the same one), so the romfs path alone does not say that a cache is still right (#1574).
use super::*;

/// Shader blocks of a 2.0.1a cache: without the link data's shaders, and with the 239 it lacked (LINKDATA_REL). 3.0.0 has 99302.
const BLOCKS_2_0_1: [usize; 2] = [99_012, 99_251];

/// The build ID of the game in `main`; None when it cannot be read.
pub fn id(main: &Path) -> Option<String> {
    crate::dump::main_build_id(main)
}

/// True when the cache's shaders come from another game version than `main`. Never a guess: a `main` that cannot be read says
/// nothing, and a cache from before the ID was recorded only counts when it has the shader count of 2.0.1a and the game is not that.
pub fn changed(marker: &Marker, main: &Path) -> bool {
    let Some(now) = id(main) else { return false };
    if marker.game.is_empty() {
        return BLOCKS_2_0_1.contains(&marker.blocks) && now != crate::dump::BUILD_ID_2_0_1;
    }
    marker.game != now
}

/// Records the game of a finished cache from before the ID was recorded, so that the next game version is noticed.
pub fn note(job: &Job) -> Result<(), String> {
    let mut marker = read_marker(&job.game_dir);
    match id(&job.main) {
        Some(now) if marker.game.is_empty() && !changed(&marker, &job.main) => {
            marker.game = now;
            write_marker(&job.game_dir, &marker)
        }
        _ => Ok(()),
    }
}

/// The marker Set up starts from. Another romfs is a new cache. Another game version in the same place only has its shader list read
/// again: every translated shader stays (`run` translates those without a row), and so do the translator revision and the storage.
pub(super) fn begin(job: &Job) -> Marker {
    let mut marker = read_marker(&job.game_dir);
    let romfs = job.romfs_key();
    if marker.romfs != romfs {
        marker = Marker { romfs, ..Default::default() };
    } else if changed(&marker, &job.main) {
        marker.extracted = false;
        let _ = fs::remove_file(job.game_dir.join(LINKDATA_REL));
        if let Some(log) = &job.log {
            log("the shaders were prepared for another game version: the ones that changed are translated now");
        }
    }
    if let Some(now) = id(&job.main) {
        marker.game = now;
    }
    marker
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID_3_0_0: &str = "24b7f2793553d9d274609fdd0db4b90f032c50db";

    /// A game folder whose `main` has this build ID (None: no main) and whose setup.json is `marker` with the job's romfs.
    fn job(name: &str, build: Option<&str>, marker: Marker) -> Job {
        let dir = std::env::temp_dir().join(format!("pkp-shader-game-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(cache_dir(&dir)).unwrap();
        let main = dir.join("main");
        if let Some(build) = build {
            let mut head = vec![0u8; 0x70];
            head[..4].copy_from_slice(b"NSO0");
            for (i, b) in head[0x40..0x54].iter_mut().enumerate() {
                *b = u8::from_str_radix(&build[i * 2..i * 2 + 2], 16).unwrap();
            }
            fs::write(&main, head).unwrap();
        }
        let job = Job { game_dir: dir.clone(), romfs: dir.join("romfs"), romfs_base: None, main, jobs: 1, idle: false, log: None, limit: 0, compact: true };
        write_marker(&dir, &Marker { romfs: job.romfs_key(), ..marker }).unwrap();
        fs::write(dir.join(LINKDATA_REL), "").unwrap();
        job
    }

    fn finished(game: &str, blocks: usize) -> Marker {
        Marker { extracted: false, blocks, complete: true, translator: 2, storage: "compact".into(), game: game.into(), ..Default::default() }
    }

    fn stale(job: &Job) -> bool {
        changed(&read_marker(&job.game_dir), &job.main)
    }

    fn remove(job: Job) {
        let _ = fs::remove_dir_all(job.game_dir);
    }

    #[test]
    fn a_new_game_in_the_same_folder_keeps_the_finished_shaders() {
        let mut j = job("replaced", Some(ID_3_0_0), Marker { extracted: true, ..finished(crate::dump::BUILD_ID_2_0_1, 99_251) });
        let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let lines = said.clone();
        j.log = Some(std::sync::Arc::new(move |t: &str| lines.lock().unwrap().push(t.to_string())));
        assert!(stale(&j));
        let m = begin(&j);
        assert!(!m.extracted, "the shader list is read again");
        assert_eq!((m.translator, m.storage.as_str(), m.game.as_str()), (2, "compact", ID_3_0_0), "nothing is checked or packed again");
        assert!(!j.game_dir.join(LINKDATA_REL).exists());
        assert_eq!(said.lock().unwrap().len(), 1);
        // the same game again: nothing to do
        write_marker(&j.game_dir, &m).unwrap();
        assert!(!stale(&j));
        remove(j);
    }

    #[test]
    fn an_old_marker_with_the_shader_count_of_2_0_1a_is_stale_under_3_0_0_only() {
        for blocks in BLOCKS_2_0_1 {
            let j = job(&format!("old-{blocks}"), Some(ID_3_0_0), finished("", blocks));
            assert!(stale(&j));
            note(&j).unwrap();
            assert!(stale(&j), "not recorded as right");
            assert!(!begin(&j).extracted);
            remove(j);
            let j = job(&format!("same-{blocks}"), Some(crate::dump::BUILD_ID_2_0_1), finished("", blocks));
            assert!(!stale(&j), "2.0.1a is still the game");
            remove(j);
        }
    }

    #[test]
    fn an_old_marker_of_a_right_cache_is_left_alone_and_gets_its_game() {
        for blocks in [99_302, 99_100] {
            let j = job(&format!("right-{blocks}"), Some(ID_3_0_0), finished("", blocks));
            assert!(!stale(&j));
            let m = begin(&j);
            assert!(m.complete && j.game_dir.join(LINKDATA_REL).is_file());
            note(&j).unwrap();
            let m = read_marker(&j.game_dir);
            assert_eq!((m.game.as_str(), m.blocks, m.complete, m.translator), (ID_3_0_0, blocks, true, 2));
            remove(j);
        }
    }

    #[test]
    fn an_unreadable_main_says_nothing() {
        for (name, game, blocks) in [("none-old", "", 99_012), ("none-new", ID_3_0_0, 99_302)] {
            let j = job(name, None, finished(game, blocks));
            assert!(!stale(&j));
            note(&j).unwrap();
            assert_eq!(read_marker(&j.game_dir).game, game);
            assert_eq!(begin(&j).game, game, "the known game is kept");
            fs::write(&j.main, b"NSO0").unwrap();
            assert!(!stale(&j), "a cut-off main");
            remove(j);
        }
    }

    #[test]
    fn a_marker_without_the_field_still_reads() {
        let m: Marker = serde_json::from_str(r#"{"romfs":"r","extracted":false,"blocks":99302,"complete":true,"translator":2,"storage":"compact"}"#).unwrap();
        assert!(m.game.is_empty() && m.complete);
    }
}
