// SPDX-License-Identifier: GPL-3.0-or-later
//! Linux and macOS use the native translator's memory limits and retry policy.
//! Stage at most one batch of loose output, as budgeted by preflight.
use super::*;
use crate::shader_archive;

pub fn setup_marker(dir: &Path, romfs: &Path, blocks: usize, compact: bool) -> Marker {
    Marker {
        romfs: romfs.to_string_lossy().into_owned(),
        blocks,
        extracted: true,
        storage: storage_of(dir, &read_marker(dir), compact).into(),
        ..Default::default()
    }
}

pub fn pack_overlay(dir: &Path, cancel: &AtomicBool) -> Result<(), String> {
    if storage_of(dir, &read_marker(dir), false) == "compact" {
        let (_, finished) = shader_archive::compact(dir, None, None, cancel, |_, _| {})?;
        if !finished {
            return Err("cancelled".into());
        }
    }
    Ok(())
}

pub fn full(
    dir: &Path,
    mut marker: Marker,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(&str, u64, u64, &str),
    mut translate: impl FnMut(&Path, &mut dyn FnMut(&str)) -> Result<bool, String>,
) -> Result<(), String> {
    let cache = cache_dir(dir);
    let corpus = cache.join("corpus");
    let spirv = dir.join(SPIRV_REL);
    let stage = cache.join(".translate");
    let (header, mut todo) = read_tsv(&corpus.join("unique_all.tsv"))?;
    if todo.len() != marker.blocks || todo.is_empty() {
        return Err("Incomplete shader list".into());
    }
    if spirv.join("results.tsv").is_file() {
        let (_, rows) = stage_rows(&spirv)?;
        let known: HashSet<_> = rows.iter().map(|r| first_col(r)).collect();
        todo.retain(|r| !known.contains(first_col(r)));
    }
    let total = marker.blocks as u64;
    let mut done = total - todo.len() as u64;
    let mut report = |n| {
        progress(
            "translate",
            n,
            total,
            &format!("Translating shaders: {n} of {total}..."),
        )
    };
    report(done);
    if !todo.is_empty() {
        write_marker(dir, &marker)?;
    }
    pack_overlay(dir, cancel)?;
    for chunk in todo.chunks(CHUNK) {
        if cancel.load(Ordering::Acquire) {
            return Err("cancelled".into());
        }
        if stage.exists() {
            fs::remove_dir_all(&stage).map_err(|e| e.to_string())?;
        }
        fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
        fs::write(
            corpus.join("unique.tsv"),
            format!("{header}\n{}\n", chunk.join("\n")),
        )
        .map_err(|e| e.to_string())?;
        let complete = translate(&stage, &mut |line| {
            if let Some(n) = line
                .split('/')
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
            {
                report(done + n.min(chunk.len() as u64));
            }
        })?;
        if !complete || cancel.load(Ordering::Acquire) {
            let _ = fs::remove_dir_all(&stage);
            return Err("cancelled".into());
        }
        let (columns, rows) = stage_rows(&stage)?;
        let expected: HashSet<_> = chunk.iter().map(|r| first_col(r)).collect();
        if rows.len() != chunk.len()
            || rows.iter().map(|r| first_col(r)).collect::<HashSet<_>>() != expected
        {
            return Err("Translator returned an incomplete shader batch".into());
        }
        if marker.storage == "compact" {
            // An index row is a resume checkpoint. Publish it only once the segment is on disk.
            let hashes: Vec<_> = rows
                .iter()
                .filter(|r| matches!(col(r, 4), "ok" | "ok-retry" | "invalid"))
                .map(|r| first_col(r).to_owned())
                .collect();
            // Finish a started segment and publish its rows together. Pause before the next batch.
            let (moved, _) = shader_archive::compact(
                dir,
                Some(&stage),
                Some(&hashes),
                &AtomicBool::new(false),
                |_, _| {},
            )?;
            if moved.shaders != hashes.len() as u64 {
                return Err("The shader archive is missing translated shaders".into());
            }
            append_rows(&spirv, &columns, &rows)?;
        } else {
            commit_stage(&stage, &spirv)?;
        }
        let _ = fs::remove_dir_all(&stage);
        done += chunk.len() as u64;
        report(done);
    }
    if cancel.load(Ordering::Acquire) {
        return Err("cancelled".into());
    }
    marker.complete = true;
    marker.translator = translator_rev();
    write_marker(dir, &marker)?;
    let _ = fs::remove_dir_all(corpus);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0123456789abcdef";
    const B: &str = "1000000000000001";
    const HEADER: &str =
        "hash\tgroup\tstage\tstages_using\tstatus\tms\tspv_bytes\tresources\terror";

    fn setup(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("native-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(SPIRV_REL)).unwrap();
        fs::create_dir_all(cache_dir(&dir).join("corpus")).unwrap();
        dir
    }

    #[test]
    fn full_setup_resumes_quick_start_and_packs_runtime_files() {
        let dir = setup("resume");
        let corpus = cache_dir(&dir).join("corpus");
        let spirv = dir.join(SPIRV_REL);
        let cancel = AtomicBool::new(false);
        fs::write(corpus.join("unique_all.tsv"), format!("hash\n{A}\n{B}\n")).unwrap();
        let mut marker = setup_marker(&dir, Path::new("game"), 2, true);
        marker.quick = true;
        marker.translator = translator_rev();
        write_marker(&dir, &marker).unwrap();
        fs::write(spirv.join(format!("{A}.spv")), b"prev").unwrap();
        fs::write(
            spirv.join("results.tsv"),
            format!("{HEADER}\n{A}\tg\tv\t1\tok\t1\t4\tattr\t\n"),
        )
        .unwrap();
        // A crash left the starter loose. The recorded archive choice wins on resume.
        let marker = setup_marker(&dir, Path::new("game"), 2, false);
        assert_eq!(marker.storage, "compact");
        let run = |write_output| {
            full(
                &dir,
                marker.clone(),
                &cancel,
                &mut |_, _, _, _| {},
                |stage, _| {
                    assert_eq!(
                        fs::read_to_string(corpus.join("unique.tsv")).unwrap(),
                        format!("hash\n{B}\n")
                    );
                    fs::write(
                        stage.join("results.tsv"),
                        format!("{HEADER}\n{B}\tg\tv\t1\tok-retry\t2\t4\tattr\t\n"),
                    )
                    .unwrap();
                    if write_output {
                        fs::write(stage.join(format!("{B}.spv")), b"next").unwrap();
                    }
                    Ok(true)
                },
            )
        };
        assert!(run(false).is_err());
        assert!(!is_complete(&dir));
        assert_eq!(stage_rows(&spirv).unwrap().1.len(), 1);
        run(true).unwrap();
        assert!(is_complete(&dir));
        assert_eq!(read_marker(&dir).storage, "compact");
        assert_eq!(stage_rows(&spirv).unwrap().1.len(), 2);
        let runtime = "2000000000000002";
        fs::write(spirv.join(format!("{runtime}.spv")), b"live").unwrap();
        crate::host::native_translate_shaders(&dir, &cancel, false, None).unwrap();
        let archive = shader_archive::Archive::open(&dir);
        assert_eq!(archive.read(A).unwrap(), b"prev");
        assert_eq!(archive.read(B).unwrap(), b"next");
        assert_eq!(archive.read(runtime).unwrap(), b"live");
        assert!(shader_archive::loose_files(&dir).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn new_setup_defaults_to_packed_and_respects_loose_choice() {
        let dir = setup("choice");
        let marker = |compact| setup_marker(&dir, Path::new("game"), 1, compact);
        assert_eq!(marker(true).storage, "compact");
        assert_eq!(marker(false).storage, "loose");
        fs::write(
            cache_dir(&dir).join("corpus/unique_all.tsv"),
            format!("hash\n{A}\n"),
        )
        .unwrap();
        full(
            &dir,
            marker(false),
            &AtomicBool::new(false),
            &mut |_, _, _, _| {},
            |stage, _| {
                fs::write(
                    stage.join("results.tsv"),
                    format!("{HEADER}\n{A}\tg\tv\t1\tok\t1\t4\tattr\t\n"),
                )
                .unwrap();
                fs::write(stage.join(format!("{A}.spv")), b"data").unwrap();
                Ok(true)
            },
        )
        .unwrap();
        assert_eq!(marker(true).storage, "loose");
        assert_eq!(shader_archive::storage(&dir).mode, "loose");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn paused_full_setup_keeps_completed_segments() {
        let dir = setup("paused");
        let corpus = cache_dir(&dir).join("corpus");
        let hashes: Vec<_> = (0..=CHUNK).map(|n| format!("{n:016x}")).collect();
        fs::write(
            corpus.join("unique_all.tsv"),
            format!("hash\n{}\n", hashes.join("\n")),
        )
        .unwrap();
        let cancel = AtomicBool::new(false);
        let run = |pause| {
            let marker = setup_marker(&dir, Path::new("game"), hashes.len(), true);
            full(&dir, marker, &cancel, &mut |_, _, _, _| {}, |stage, _| {
                let (_, rows) = read_tsv(&corpus.join("unique.tsv"))?;
                if rows.len() == 1 && pause {
                    return Ok(false);
                }
                assert_eq!(rows.len(), if pause { CHUNK } else { 1 });
                let mut table = format!("{HEADER}\n");
                for (i, h) in rows.iter().enumerate() {
                    let status = if i == 0 {
                        fs::write(stage.join(format!("{h}.spv")), b"data").unwrap();
                        "ok"
                    } else {
                        "unsupported"
                    };
                    table.push_str(&format!("{h}\tg\tv\t1\t{status}\t1\t4\tattr\t\n"));
                }
                fs::write(stage.join("results.tsv"), table).unwrap();
                Ok(true)
            })
        };
        assert_eq!(run(true).unwrap_err(), "cancelled");
        assert!(!is_complete(&dir));
        assert_eq!(
            shader_archive::Archive::open(&dir)
                .read(&hashes[0])
                .unwrap(),
            b"data"
        );
        run(false).unwrap();
        assert!(is_complete(&dir));
        assert_eq!(stage_rows(&dir.join(SPIRV_REL)).unwrap().1.len(), CHUNK + 1);
        assert_eq!(
            shader_archive::Archive::open(&dir)
                .read(&hashes[CHUNK])
                .unwrap(),
            b"data"
        );
        assert!(shader_archive::loose_files(&dir).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
