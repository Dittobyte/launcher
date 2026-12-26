// SPDX-License-Identifier: GPL-3.0-or-later
//! Quick Start. Only the launcher writes the cache. The runtime sees a completed
//! shader and its binding record together via a per-session reply.
use super::*;
use crate::harness::{Mode, Worker};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

const STARTERS: &str = include_str!("quick_shaders.txt");

pub fn active(dir: &Path) -> bool {
    let m = read_marker(dir);
    m.quick
        && !m.complete
        && m.translator == translator_rev()
        && m.blocks > 0
        && cache_dir(dir).join("corpus/unique_all.tsv").is_file()
        && dir.join(SPIRV_REL).join("results.tsv").is_file()
}

pub fn ready(dir: &Path, enabled: bool) -> bool {
    is_complete(dir) || (enabled && active(dir))
}

pub fn progress(dir: &Path) -> Option<(usize, usize)> {
    if !active(dir) {
        return None;
    }
    let s = fs::read_to_string(cache_dir(dir).join("quick.progress")).ok()?;
    let (a, b) = s.split_once('/')?;
    let done = a.parse().ok()?;
    let total = b.parse().ok()?;
    (total > 0 && done <= total).then_some((done, total))
}

fn valid(h: &str) -> bool {
    h.len() == 16 && h.bytes().all(|c| c.is_ascii_hexdigit())
}

fn priority(order: &str) -> HashSet<&str> {
    order
        .lines()
        .chain(STARTERS.split_ascii_whitespace())
        .filter(|h| valid(h))
        .collect()
}

struct Queue {
    dir: PathBuf,
    corpus: PathBuf,
    stage: PathBuf,
    header: String,
    pending: HashMap<String, String>,
    resources: HashMap<String, String>,
    total: usize,
    worker: Worker,
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.worker.stop();
    }
}

impl Queue {
    fn open(dir: &Path, exe: &Path, jobs: usize, idle: bool) -> Result<Self, String> {
        let cache = cache_dir(dir);
        let corpus = cache.join("corpus");
        let (header, rows) = read_tsv(&corpus.join("unique_all.tsv"))?;
        let total = rows.len();
        let mut pending = HashMap::new();
        for row in rows {
            let h = first_col(&row);
            if !valid(h) || pending.insert(h.to_owned(), row).is_some() {
                return Err("Invalid shader list. Run full setup.".into());
            }
        }
        if total == 0 || total != read_marker(dir).blocks {
            return Err("Incomplete shader list. Run full setup.".into());
        }
        let results = dir.join(SPIRV_REL).join("results.tsv");
        let mut resources = HashMap::new();
        if results.is_file() {
            let (columns, rows) = read_tsv(&results)?;
            let index = columns
                .split('\t')
                .position(|s| s == "resources")
                .ok_or("Missing shader resources column")?;
            for row in rows {
                if row.split('\t').count() != columns.split('\t').count() {
                    continue;
                }
                let h = first_col(&row);
                pending.remove(h);
                resources.insert(h.to_owned(), col(&row, index).to_owned());
            }
        }
        let stage = cache.join("quick-stage");
        if stage.exists() {
            fs::remove_dir_all(&stage).map_err(|e| e.to_string())?;
        }
        let worker = Worker::start(
            exe,
            &stage,
            jobs,
            if jobs == 1 { Mode::Safe } else { Mode::Fast },
            idle,
        )?;
        Ok(Self {
            dir: dir.to_owned(),
            corpus,
            stage,
            header,
            pending,
            resources,
            total,
            worker,
        })
    }

    fn record(&self) {
        let _ = fs::write(
            cache_dir(&self.dir).join("quick.progress"),
            format!("{}/{}", self.total - self.pending.len(), self.total),
        );
    }

    fn batch(&mut self, hashes: &[String], cancel: &AtomicBool) -> Result<bool, String> {
        let mut text = format!("{}\n", self.header);
        for h in hashes {
            text.push_str(self.pending.get(h).ok_or("Unexpected shader request")?);
            text.push('\n');
        }
        fs::write(self.corpus.join("unique.tsv"), text).map_err(|e| e.to_string())?;
        let corpus = self.corpus.clone();
        self.translate(&corpus, hashes, cancel)
    }

    fn translate(
        &mut self,
        input: &Path,
        hashes: &[String],
        cancel: &AtomicBool,
    ) -> Result<bool, String> {
        if cancel.load(Ordering::Acquire) {
            return Ok(false);
        }
        if !self
            .worker
            .run_chunk(input, cancel, None, |_| {})
            .map_err(|e| e.message)?
        {
            return Ok(false);
        }
        crate::harness::check_native_results(&self.stage).map_err(|e| e.message)?;
        let (header, rows) = stage_rows(&self.stage)?;
        let index = header
            .split('\t')
            .position(|s| s == "resources")
            .ok_or("Missing shader resources column")?;
        let expected: HashSet<_> = hashes.iter().map(String::as_str).collect();
        if rows.len() != hashes.len()
            || rows.iter().map(|r| first_col(r)).collect::<HashSet<_>>() != expected
        {
            return Err("Translator returned an incomplete shader batch".into());
        }
        let spirv = self.dir.join(SPIRV_REL);
        for row in &rows {
            let h = first_col(row);
            let src = self.stage.join(format!("{h}.spv"));
            if src.is_file() {
                fs::rename(&src, spirv.join(format!("{h}.spv"))).map_err(|e| e.to_string())?;
            } else if col(row, 4) == "ok" {
                return Err(format!("Missing shader output {h}"));
            }
        }
        append_rows(&spirv, &header, &rows)?;
        for row in rows {
            let h = first_col(&row);
            self.pending.remove(h);
            self.resources
                .insert(h.to_owned(), col(&row, index).to_owned());
        }
        Ok(true)
    }

    fn demand(&mut self, io: &Path, hash: String, cancel: &AtomicBool) -> Result<(), String> {
        if !valid(&hash) {
            return Err("Invalid shader request".into());
        }
        let one = std::slice::from_ref(&hash);
        if self.pending.contains_key(&hash) {
            if !self.batch(one, cancel)? {
                return Ok(());
            }
        } else if !self.resources.contains_key(&hash) {
            // A run-time block. The harness reads columns 10..12 from the manifest.
            fs::write(
                io.join("manifest.tsv"),
                format!("runtime\n{}{}\tcode.bin\tctrl.bin\n", "\t".repeat(10), hash),
            )
            .map_err(|e| e.to_string())?;
            if !self.translate(io, one, cancel)? {
                return Ok(());
            }
        }
        let record = self.resources.get(&hash).ok_or("Missing shader reply")?;
        let tmp = io.join("reply.tmp");
        fs::write(&tmp, record)
            .and_then(|_| fs::rename(tmp, io.join(format!("{hash}.ready"))))
            .map_err(|e| e.to_string())
    }
}

fn pack(dir: &Path, marker: &Marker) -> Result<(), String> {
    if marker.storage == "compact" {
        crate::shader_archive::compact(dir, None, None, &AtomicBool::new(false), |_, _| {})?;
    }
    Ok(())
}

fn publish(dir: &Path, mut marker: Marker, finished: bool) -> Result<(), String> {
    marker.complete = finished;
    marker.quick = !finished;
    marker.translator = translator_rev();
    marker.extracted = !finished;
    write_marker(dir, &marker)?;
    if finished {
        let _ = fs::remove_dir_all(cache_dir(dir).join("corpus"));
        let _ = fs::remove_file(cache_dir(dir).join("quick.progress"));
    }
    Ok(())
}

pub fn seed(
    dir: &Path,
    exe: &Path,
    mut marker: Marker,
    jobs: usize,
    idle: bool,
    cancel: &AtomicBool,
    mut report: impl FnMut(Progress),
) -> Result<bool, String> {
    marker.quick = false;
    write_marker(dir, &marker)?;
    let mut q = Queue::open(dir, exe, jobs, idle)?;
    let order = fs::read_to_string(dir.join("shader_order.txt")).unwrap_or_default();
    let first = priority(&order);
    let mut keys: Vec<_> = q
        .pending
        .iter()
        .filter(|(h, r)| {
            first.contains(h.as_str()) || col(r, 6) == "main" || col(r, 6).starts_with("LD_")
        })
        .map(|(h, _)| h.clone())
        .collect();
    // Unrecognised corpus with no usable starter list: keep the full path.
    if keys.is_empty() && q.resources.is_empty() {
        keys.extend(q.pending.keys().cloned());
    }
    keys.sort_unstable();
    let mut done = 0;
    let mut tick = |done| {
        report(Progress {
            state: RunState::Running,
            phase: "translate".into(),
            done,
            total: keys.len() as u64,
            message: format!("Translating shaders: {} of {}", done, keys.len()),
            overall_pct: None,
        })
    };
    tick(done);
    for chunk in keys.chunks(500) {
        if !q.batch(chunk, cancel)? {
            return Ok(false);
        }
        done += chunk.len() as u64;
        tick(done);
        if marker.storage == "compact" {
            crate::shader_archive::compact(dir, None, Some(chunk), cancel, |_, _| {})?;
        }
    }
    if cancel.load(Ordering::Acquire) {
        return Ok(false);
    }
    q.record();
    publish(dir, marker, q.pending.is_empty())?;
    Ok(true)
}

pub struct Session {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Result<bool, String>>>,
    dir: PathBuf,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Session {
    pub fn start(
        dir: &Path,
        exe: PathBuf,
        cmd: &mut Command,
        free_bytes: fn(&Path) -> Option<u64>,
    ) -> Result<Self, String> {
        let io = cache_dir(dir).join("quick-live");
        if io.exists() {
            fs::remove_dir_all(&io).map_err(|e| e.to_string())?;
        }
        fs::create_dir_all(&io).map_err(|e| e.to_string())?;
        let mut queue = Queue::open(dir, &exe, 1, true)?;
        cmd.env("NXRT_NVN_QUICK_LIVE", "1");
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let thread = std::thread::Builder::new()
            .name("shader-queue".into())
            .spawn(move || {
                let order =
                    fs::read_to_string(queue.dir.join("shader_order.txt")).unwrap_or_default();
                let first = priority(&order);
                let mut rest: Vec<_> = queue.pending.keys().cloned().collect();
                rest.sort_unstable_by_key(|h| first.contains(h.as_str()));
                let mut next = Instant::now();
                let mut last = next;
                let mut spare = true;
                while !cancel.load(Ordering::Acquire) {
                    let request = io.join("request");
                    if let Ok(hash) = fs::read_to_string(&request) {
                        fs::remove_file(request).map_err(|e| e.to_string())?;
                        queue.demand(&io, hash, &cancel)?;
                        next = Instant::now() + Duration::from_millis(500);
                    } else if !rest.is_empty() && Instant::now() >= next {
                        // A fresh pulse means recent presents were stable. Stop on slow frames, loading, or a minimised game.
                        let stable = fs::metadata(io.join("stable"))
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.elapsed().ok())
                            .is_some_and(|d| d < Duration::from_millis(1500));
                        if stable && spare {
                            let chunk: Vec<_> = (0..4)
                                .filter_map(|_| rest.pop())
                                .filter(|h| queue.pending.contains_key(h))
                                .collect();
                            if !chunk.is_empty() && !queue.batch(&chunk, &cancel)? {
                                break;
                            }
                        }
                        next = Instant::now()
                            + Duration::from_millis(if stable && spare { 20 } else { 250 });
                    } else {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    if last.elapsed() >= Duration::from_secs(2) {
                        // The loose overlay can grow beyond the packed estimate during a long play session.
                        spare = free_bytes(&queue.dir).is_none_or(|n| n > 2 << 30)
                            && crate::host::memory::probe().is_none_or(|m| m.available > 1 << 30);
                        queue.record();
                        last = Instant::now();
                    }
                }
                queue.record();
                Ok(queue.pending.is_empty())
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stop,
            thread: Some(thread),
            dir: dir.to_owned(),
        })
    }

    pub fn finish(mut self) -> Result<(), String> {
        self.stop.store(true, Ordering::Release);
        let done = self
            .thread
            .take()
            .unwrap()
            .join()
            .map_err(|_| "Shader worker stopped")??;
        let marker = read_marker(&self.dir);
        pack(&self.dir, &marker)?;
        if done {
            publish(&self.dir, marker, true)?;
        }
        let _ = fs::remove_dir_all(cache_dir(&self.dir).join("quick-live"));
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn until(mut check: impl FnMut() -> bool) {
        let start = Instant::now();
        while !check() {
            assert!(start.elapsed() < Duration::from_secs(6), "worker timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn starter_then_demand_then_background_across_sessions() {
        let dir = std::env::temp_dir().join(format!("quick start {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let corpus = cache_dir(&dir).join("corpus");
        fs::create_dir_all(&corpus).unwrap();
        fs::create_dir_all(dir.join(SPIRV_REL)).unwrap();
        let exe = dir.join("translator");
        // A stand-in for the harness's line protocol. No game files or game process.
        fs::write(&exe,r#"#!/bin/sh
set -eu
while [ "$1" != "--out" ]; do shift; done
out="$2"
mkdir -p "$out"
while IFS= read -r input; do
  [ "$input" != quit ] || exit 0
  printf 'hash\tgroup\tstage\tstages_using\tstatus\tms\tspv_bytes\tresources\terror\n' > "$out/results.tsv"
  if [ -f "$input/unique.tsv" ]; then col=1; file=unique.tsv; else col=11; file=manifest.tsv; fi
  tail -n+2 "$input/$file" | cut -f"$col" | while read -r h; do
    printf 'blob' > "$out/$h.spv"
    printf '%s\tg\tv\t1\tok\t1\t4\tbindings\t\n' "$h" >> "$out/results.tsv"
  done
  echo 'chunk done'
done
"#).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let hashes = [
            "821538a4398f85a7",
            "1000000000000001",
            "2000000000000002",
            "3000000000000003",
        ];
        fs::write(
            corpus.join("unique_all.tsv"),
            format!("hash\n{}", hashes.join("\n")),
        )
        .unwrap();
        fs::write(dir.join("shader_order.txt"), hashes[1]).unwrap();
        let marker = native::setup_marker(&dir, Path::new("romfs"), 4, true);
        assert_eq!(marker.storage, "compact");
        let cancel = AtomicBool::new(true);
        assert!(!seed(&dir, &exe, marker.clone(), 1, true, &cancel, |_| {}).unwrap());
        assert!(!ready(&dir, true));
        cancel.store(false, Ordering::Release);
        assert!(seed(&dir, &exe, marker, 1, true, &cancel, |_| {}).unwrap());
        assert_eq!(progress(&dir), Some((2, 4)));
        assert_eq!(crate::shader_archive::storage(&dir).mode, "compact");
        assert!(ready(&dir, true) && !ready(&dir, false));
        let io = cache_dir(&dir).join("quick-live");
        let start =
            || Session::start(&dir, exe.clone(), &mut Command::new("unused"), |_| None).unwrap();
        let session = start();
        for h in [hashes[2], "4000000000000004"] {
            fs::write(io.join("request.tmp"), h).unwrap();
            fs::rename(io.join("request.tmp"), io.join("request")).unwrap();
            until(|| io.join(format!("{h}.ready")).is_file());
            assert_eq!(
                fs::read_to_string(io.join(format!("{h}.ready"))).unwrap(),
                "bindings"
            );
        }
        session.finish().unwrap();
        assert_eq!(progress(&dir), Some((3, 4)));
        let session = start();
        fs::write(io.join("stable"), "1").unwrap();
        until(|| {
            dir.join(SPIRV_REL)
                .join(format!("{}.spv", hashes[3]))
                .is_file()
        });
        session.finish().unwrap();
        assert!(is_complete(&dir) && !active(&dir));
        assert_eq!(
            read_tsv(&dir.join(SPIRV_REL).join("results.tsv"))
                .unwrap()
                .1
                .len(),
            5
        );
        assert!(!corpus.exists());
        assert!(crate::shader_archive::loose_files(&dir).is_empty());
        let archive = crate::shader_archive::Archive::open(&dir);
        assert_eq!(archive.read("4000000000000004").unwrap(), b"blob");
        for h in hashes {
            assert_eq!(archive.read(h).unwrap(), b"blob");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
