// SPDX-License-Identifier: GPL-3.0-or-later
//! Which game version a shader cache was made from. New game files can replace the old ones in the same folder (a .nup is always
//! unpacked to the same one), so the romfs path alone does not say that a cache is still right (#1574).
use super::*;

/// The shader blocks of a finished cache and the game version that has that many. 2.0.1a: without the link data's shaders, and with the
/// 239 it lacked (LINKDATA_REL).
const KNOWN_BLOCKS: [(usize, &str); 3] =
    [(99_012, crate::dump::BUILD_ID_2_0_1), (99_251, crate::dump::BUILD_ID_2_0_1), (99_302, crate::dump::BUILD_ID_3_0_0)];

/// The game a cache with this many shader blocks was made from; None for a count that is not known.
fn implied(blocks: usize) -> Option<&'static str> {
    KNOWN_BLOCKS.iter().find(|(n, _)| *n == blocks).map(|(_, game)| *game)
}

/// The build ID of the game in `main`; None when it cannot be read.
pub fn id(main: &Path) -> Option<String> {
    crate::dump::main_build_id(main)
}

/// True when the cache's shaders come from another game version than `main`. Never a guess: a `main` that cannot be read says
/// nothing, and a cache from before the ID was recorded only counts when its number of shaders is that of another version.
pub fn changed(marker: &Marker, main: &Path) -> bool {
    let Some(now) = id(main) else { return false };
    if marker.game.is_empty() {
        return implied(marker.blocks).is_some_and(|made_from| made_from != now);
    }
    marker.game != now
}

/// Records the game of a finished cache from before the ID was recorded, so that the next game version is noticed. Only when its
/// number of shaders confirms the version: a wrong ID would hide a cache of another version for good.
pub fn note(job: &Job) -> Result<(), String> {
    let mut marker = read_marker(&job.game_dir);
    let Some(now) = id(&job.main).filter(|_| marker.game.is_empty()) else { return Ok(()) };
    if implied(marker.blocks) == Some(now.as_str()) {
        marker.game = now;
        return write_marker(&job.game_dir, &marker);
    }
    if let Some(log) = &job.log {
        log(&format!("the shader cache does not say which game version it was made from, and its {} shaders do not tell: left as it is", marker.blocks));
    }
    Ok(())
}

/// The marker Set up starts from. Another romfs, or another game version in the same place, has its shader list read again. Every
/// translated shader stays (`run` translates those without a row), and so do a finished cache's translator revision and storage: a
/// moved folder must not send its shaders through the check for older translators.
pub(super) fn begin(job: &Job) -> Marker {
    let mut marker = read_marker(&job.game_dir);
    let romfs = job.romfs_key();
    if marker.romfs != romfs {
        marker = if marker.complete {
            Marker { romfs, extracted: false, blocks: 0, complete: false, ..marker }
        } else {
            Marker { romfs, ..Default::default() }
        };
        let _ = fs::remove_file(job.game_dir.join(LINKDATA_REL));
    } else if changed(&marker, &job.main) {
        marker.extracted = false;
        let _ = fs::remove_file(job.game_dir.join(LINKDATA_REL));
        if let Some(log) = &job.log {
            log("the shaders were prepared for another game version: the ones that changed are translated now");
        }
    }
    // the ID only goes on a list that is read now, or that is known to be this game's: `note` looks at the others at the end
    let listed = marker.extracted && cache_dir(&job.game_dir).join("corpus").join("unique_all.tsv").is_file();
    if let Some(now) = id(&job.main).filter(|now| !listed || implied(marker.blocks) == Some(now.as_str())) {
        marker.game = now;
    }
    marker
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::dump::{BUILD_ID_2_0_1 as ID_2_0_1, BUILD_ID_3_0_0 as ID_3_0_0};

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
        let mut j = job("replaced", Some(ID_3_0_0), Marker { extracted: true, ..finished(ID_2_0_1, 99_251) });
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
    fn an_old_marker_with_the_shader_count_of_another_version_is_stale() {
        for (blocks, made_from, other) in [(99_012, ID_2_0_1, ID_3_0_0), (99_251, ID_2_0_1, ID_3_0_0), (99_302, ID_3_0_0, ID_2_0_1)] {
            let j = job(&format!("old-{blocks}"), Some(other), finished("", blocks));
            assert!(stale(&j));
            note(&j).unwrap();
            assert!(stale(&j) && read_marker(&j.game_dir).game.is_empty(), "not recorded as right");
            let m = begin(&j);
            assert_eq!((m.extracted, m.game.as_str()), (false, other), "the list is read again, from this game");
            remove(j);
            // the game it was made from: left alone, and it gets its ID
            let j = job(&format!("right-{blocks}"), Some(made_from), finished("", blocks));
            assert!(!stale(&j));
            assert!(begin(&j).complete && j.game_dir.join(LINKDATA_REL).is_file());
            note(&j).unwrap();
            let m = read_marker(&j.game_dir);
            assert_eq!((m.game.as_str(), m.blocks, m.complete, m.translator), (made_from, blocks, true, 2));
            remove(j);
        }
    }

    #[test]
    fn an_unknown_shader_count_causes_no_work_and_is_not_recorded() {
        let mut j = job("unknown", Some(ID_3_0_0), Marker { extracted: true, ..finished("", 99_100) });
        let corpus = cache_dir(&j.game_dir).join("corpus");
        fs::create_dir_all(&corpus).unwrap();
        fs::write(corpus.join("unique_all.tsv"), "hash\n").unwrap();
        let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let lines = said.clone();
        j.log = Some(std::sync::Arc::new(move |t: &str| lines.lock().unwrap().push(t.to_string())));
        assert!(!stale(&j));
        note(&j).unwrap();
        assert!(read_marker(&j.game_dir).game.is_empty() && said.lock().unwrap()[0].contains("99100"));
        let m = begin(&j);
        assert!(m.extracted && m.complete && m.game.is_empty(), "a kept list of an unknown game gets no ID");
        fs::remove_file(corpus.join("unique_all.tsv")).unwrap();
        assert_eq!(begin(&j).game, ID_3_0_0, "a list that is read again is this game's");
        remove(j);
    }

    #[test]
    fn a_finished_cache_keeps_its_translator_revision_when_the_game_files_moved() {
        for (name, complete, kept) in [("moved", true, (2, "compact")), ("moved-unfinished", false, (0, ""))] {
            let mut j = job(name, Some(ID_3_0_0), Marker { extracted: true, complete, ..finished(ID_3_0_0, 99_302) });
            j.romfs = j.game_dir.join("elsewhere");
            let m = begin(&j);
            assert_eq!((m.translator, m.storage.as_str()), kept);
            assert_eq!((m.extracted, m.blocks, m.complete, m.romfs), (false, 0, false, j.romfs_key()), "the list is read again");
            assert_eq!(m.game, ID_3_0_0);
            assert!(!j.game_dir.join(LINKDATA_REL).exists());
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
