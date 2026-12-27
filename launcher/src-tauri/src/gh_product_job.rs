// SPDX-License-Identifier: GPL-3.0-or-later
//! A game whose releases come from a GitHub repository: the part with the network and the AppHandle. One `GhProduct` per game (a
//! static: its state lives as long as the launcher) fetches the release list (once per session unless refreshed, cached in
//! `<app local data>/<id>/releases.json` and served from there offline) and runs one download at a time: the asset is downloaded into
//! `<id>/<tag>/`, checked against its size and SHA-256 (download.rs), unpacked there by the system's tar (update::extract) and handed
//! to the game's own `Place`, which puts it where the game keeps its install. The `<tag>/` folder is then deleted. Progress goes out as
//! `<id>-progress` (gh_product::Progress) and is kept for the status of a page opened later. The pure part is gh_product.rs.
//! Zonith still runs its own copy of this (zonith_cmds.rs); Crest uses this one (crest_cmds.rs).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::gh_product::{self, GhRelease, Latest, Progress};

const LIST_LIMIT: u64 = 4 << 20;

/// What the game does with an unpacked release: (the package's top folder, the cancel flag). Runs on the job's thread.
pub type Place = Box<dyn FnOnce(&Path, &AtomicBool) -> Result<(), String> + Send>;

pub struct GhProduct {
    /// the folder name under app local data and the event's prefix
    pub id: &'static str,
    /// the game's name, for messages and release titles
    pub name: &'static str,
    /// the API's release list (unauthenticated; 404 = not public yet)
    pub releases_url: &'static str,
    busy: AtomicBool,
    cancel: AtomicBool,
    progress: Mutex<Option<Progress>>,
    /// the last release list (None until asked) and why it could not be fetched ("not_public" | "offline")
    releases: Mutex<Option<(Vec<GhRelease>, Option<String>)>>,
    /// ETag of the last API response so 304 Not Modified spends no GitHub API quota
    etag: Mutex<Option<String>>,
}

/// Holds the product's one job; dropping it frees the product for the next.
pub struct Claim(&'static GhProduct);

impl Drop for Claim {
    fn drop(&mut self) {
        self.0.busy.store(false, SeqCst);
    }
}

/// Registry catalog and installation both use the same platform package rules.
pub fn experiment_suffix(game: &str) -> Option<&'static str> {
    match game {
        "ceus" if crate::ceus_cmds::SUPPORTED => Some(crate::ceus_cmds::SUFFIX),
        "crest" if crate::crest::SUPPORTED => Some(crate::crest::ASSET_SUFFIX),
        "zonith" if crate::zonith::SUPPORTED => Some(crate::zonith::ASSET_SUFFIX),
        _ => None,
    }
}

/// Runs on the registry worker. The active channel and current install stay untouched
/// until verification and placement have succeeded and the launcher restarts.
pub fn install_experiment(app: AppHandle, game: &str, release: Latest, root: &Path) -> Result<(), String> {
    let suffix = experiment_suffix(game).ok_or("No experimental package for this platform.")?;
    if !release.asset.ends_with(suffix) || root != crate::experiments::install_dir(game, &release.tag)? {
        return Err("The experimental package does not match this installation.".into());
    }
    let marker = root.join("archive.sha256");
    if root.join("current.json").exists() {
        // An experiment's tag is immutable. A changed archive must never inherit
        // the previous binary or replace a player's existing experimental data.
        return verify_experiment(game, &release.tag, root, &release.sha256);
    }
    // Stage the expected digest first. Each product writes current.json last,
    // only after its download verified and its package was put in place.
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    crate::settings::write_atomic(&marker, &release.sha256)?;
    let result = match game {
        "ceus" => crate::ceus_cmds::install_experiment(&app, root, release),
        "crest" => crate::crest_cmds::install_experiment(&app, root, release),
        "zonith" => crate::zonith_cmds::install_experiment(&app, root, release),
        _ => Err("Unknown game.".into()),
    };
    let progress = match &result {
        Ok(_) => Progress::end("done", None),
        Err(e) => Progress::end("error", Some(e.clone())),
    };
    let _ = app.emit(&format!("{game}-progress"), progress);
    result
}

/// A saved pin is usable only with that exact release and its executable present.
pub fn verify_experiment(game: &str, tag: &str, root: &Path, sha256: &str) -> Result<(), String> {
    if std::fs::read_to_string(root.join("archive.sha256")).as_deref().ok() != Some(sha256) {
        return Err(format!("The {game} {tag} download no longer matches its release."));
    }
    let matches = match game {
        "ceus" => crate::ceus_cmds::matches_experiment(root, tag),
        "crest" => crate::crest::read_current(root).is_some_and(|c| c.tag == tag && crate::crest::hosts(tag)),
        "zonith" => crate::zonith::read_current(root).is_some_and(|c| c.tag == tag),
        _ => false,
    };
    if matches { Ok(()) } else { Err(format!("The {game} experiment {tag} is missing or incomplete.")) }
}

/// Experimental installs are pinned and are changed only through the registry.
pub fn require_stable(game: &str) -> Result<(), String> {
    if crate::experiments::active(game).is_some() {
        return Err("Choose a different build in the game's channel selector.".into());
    }
    Ok(())
}

impl GhProduct {
    pub const fn new(id: &'static str, name: &'static str, releases_url: &'static str) -> GhProduct {
        GhProduct {
            id,
            name,
            releases_url,
            busy: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            progress: Mutex::new(None),
            releases: Mutex::new(None),
            etag: Mutex::new(None),
        }
    }

    /// `<app local data>/<id>`.
    pub fn dir(&self) -> Result<PathBuf, String> {
        if let Some(root) = crate::experiments::root(self.id) {
            return Ok(root);
        }
        crate::paths::local_data_dir().map(|d| d.join(self.id)).ok_or_else(|| "The launcher's data folder is unknown.".to_string())
    }

    /// The product's job runs (the game's own jobs may claim it too, so a download and a set up never overlap).
    pub fn running(&self) -> bool {
        self.busy.load(SeqCst)
    }

    /// None: a job already runs.
    pub fn claim(&'static self) -> Option<Claim> {
        if self.busy.swap(true, SeqCst) {
            return None;
        }
        self.cancel.store(false, SeqCst);
        Some(Claim(self))
    }

    pub fn cancel(&self) {
        if self.running() {
            self.cancel.store(true, SeqCst);
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(SeqCst)
    }

    /// The flag `cancel` sets, for a job of the game's own that holds the claim (Crest's Set up).
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.cancel
    }

    /// The download's last progress while it runs.
    pub fn job(&self) -> Option<Progress> {
        let p = self.progress.lock().unwrap_or_else(|e| e.into_inner()).clone();
        p.filter(|p| p.running() && self.running())
    }

    fn emit(&self, app: &AppHandle, p: Progress) {
        *self.progress.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.clone());
        let _ = app.emit(&format!("{}-progress", self.id), p);
    }

    /// One GET of the release list with separate connect/read timeouts and conditional ETag (304 costs no API quota): the body and its
    /// tag, which `releases` keeps once the list was read whole. None: unchanged.
    fn fetch(&self, version: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        use std::io::Read;
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(20))
            .user_agent(&crate::releases::user_agent(version))
            .build();
        let mut req = agent.get(self.releases_url).set("Accept", "application/vnd.github+json");
        if let Some(tag) = self.etag.lock().unwrap_or_else(|e| e.into_inner()).as_deref() {
            req = req.set("If-None-Match", tag);
        }
        match req.call() {
            Ok(r) if r.status() == 304 => Ok(None),
            Ok(r) => {
                let tag = r.header("etag").map(str::to_string);
                let mut body = Vec::new();
                r.into_reader().take(LIST_LIMIT).read_to_end(&mut body).map_err(|_| "offline".to_string())?;
                Ok(Some((body, tag)))
            }
            Err(ureq::Error::Status(404, _)) => Err("not_public".into()),
            Err(e) => {
                diagnostic!("{}: release check failed: {e}", self.id);
                Err("offline".into())
            }
        }
    }

    /// Cheap zero-quota probe against `https://github.com/<repo>/releases/latest` before touching the API: returns true if a newer
    /// release list was fetched into the session cache.
    pub fn check_background(&self, repo: &str, version: &str) -> bool {
        if crate::experiments::active(self.id).is_some() {
            return false;
        }
        let cached_latest = self
            .releases
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|(list, _)| list.iter().find(|r| !r.prerelease).map(|r| r.tag_name.clone()));
        match crate::update_check::probe_latest_tag(repo, version) {
            Ok(crate::update_check::LatestTag::Tag(tag)) => {
                if cached_latest.as_deref() == Some(tag.as_str()) {
                    return false;
                }
                let (list, err) = self.releases(version, true);
                err.is_none() && !list.is_empty()
            }
            Ok(crate::update_check::LatestTag::NotPublic | crate::update_check::LatestTag::NoReleases) | Err(_) => false,
        }
    }

    /// The releases: this session's copy unless `refresh`, else the last start's cache file (the page asks again with `refresh`, so an
    /// installed game never waits for GitHub), else one GET, then the cache file on failure. The lock is not held over the
    /// GET: two refreshes at once each ask, and the later answer stays.
    pub fn releases(&self, version: &str, refresh: bool) -> (Vec<GhRelease>, Option<String>) {
        if !refresh {
            if let Some(v) = self.releases.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                return v;
            }
        }
        let cache = self.dir().map(|d| d.join("releases.json")).ok();
        let cached = || cache.as_ref().and_then(|c| std::fs::read(c).ok()).and_then(|b| gh_product::parse_releases(&b).ok());
        if let (false, Some(list)) = (refresh, cached()) {
            let mut mem = self.releases.lock().unwrap_or_else(|e| e.into_inner());
            return mem.get_or_insert((list, None)).clone();
        }
        let fetched = self.fetch(version).and_then(|opt| match opt {
            None => Ok(None),
            Some((b, tag)) => gh_product::parse_releases(&b).map(|l| Some((b, tag, l))).map_err(|_| "offline".to_string()),
        });
        let got = match fetched {
            Ok(Some((body, tag, list))) => {
                *self.etag.lock().unwrap_or_else(|e| e.into_inner()) = tag;
                if let Some(c) = &cache {
                    let _ = std::fs::create_dir_all(c.parent().unwrap_or(Path::new(".")));
                    if let Err(e) = crate::settings::write_atomic(c, &String::from_utf8_lossy(&body)) {
                        diagnostic!("{}: release list not cached: {e}", self.id);
                    }
                }
                (list, None)
            }
            Ok(None) => {
                let mem = self.releases.lock().unwrap_or_else(|e| e.into_inner()).clone().map(|v| v.0);
                (mem.or_else(cached).unwrap_or_default(), None)
            }
            // not public: nothing to show, whatever an older cache says
            Err(e) if e == "not_public" => {
                *self.etag.lock().unwrap_or_else(|e| e.into_inner()) = None;
                (Vec::new(), Some(e))
            }
            Err(e) => {
                let mem = self.releases.lock().unwrap_or_else(|e| e.into_inner()).clone().map(|v| v.0);
                (cached().or(mem).unwrap_or_default(), Some(e))
            }
        };
        *self.releases.lock().unwrap_or_else(|e| e.into_inner()) = Some(got.clone());
        got
    }

    /// Downloads, checks and unpacks `l` on a thread of its own, then hands the package to `place`. `claim` is this product's job; it
    /// ends with the thread. Ends with a `done`, `error` or `cancelled` progress.
    pub fn download(&'static self, app: AppHandle, claim: Claim, l: Latest, place: Place) -> Result<(), String> {
        let root = self.dir()?;
        self.emit(&app, Progress::download(0, l.size));
        std::thread::spawn(move || {
            let started = Instant::now();
            let end = match self.run(&app, &root, &l, place) {
                Ok(()) => Progress::end("done", None),
                Err(e) if self.cancelled() => {
                    diagnostic!("{}: download stopped: {e}", self.id);
                    Progress::end("cancelled", None)
                }
                Err(e) => Progress::end("error", Some(e)),
            };
            let elapsed = started.elapsed();
            let state = end.state.clone();
            // the page asks for the status as soon as it hears the end, and gets none while the job is claimed
            drop(claim);
            self.emit(&app, end);
            match state.as_str() {
                "done" => crate::notify::task_ended(&app, self.name, "Download finished.", "", elapsed, false, false),
                "error" => crate::notify::task_ended(&app, self.name, "The {name} download did not finish.", self.name, elapsed, true, false),
                _ => {}
            }
        });
        Ok(())
    }

    pub(crate) fn run(&self, app: &AppHandle, root: &Path, l: &Latest, place: Place) -> Result<(), String> {
        let dir = root.join(gh_product::safe_tag(&l.tag));
        let fwd = crate::dump::fwd;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make {}: {}", fwd(&dir), e))?;
        let pinned = crate::download::Pinned { file: &l.asset, url: &l.download_url, size: l.size, sha256: &l.sha256 };
        let mut last = Instant::now() - Duration::from_secs(1);
        let fetched = crate::download::fetch(&crate::download::agent(true), &pinned, &dir, &self.cancel, &mut |n| {
            if last.elapsed() >= Duration::from_millis(250) || n == l.size {
                last = Instant::now();
                self.emit(app, Progress::download(n, l.size));
            }
        })?;
        if !fetched {
            return Err(crate::update::CANCELLED.into());
        }
        self.emit(app, Progress::unpack());
        let _ = std::fs::remove_dir_all(dir.join("unpacked"));
        crate::update::extract(&dir, &l.asset, "unpacked", &self.cancel).map_err(|e| e.replace("the update", &format!("{} {}", self.name, l.tag)))?;
        let top = gh_product::single_top(&dir.join("unpacked")).ok_or_else(|| format!("{} {} did not unpack as expected: its archive should hold one folder.", self.name, l.tag))?;
        place(&top, &self.cancel)?;
        // the package is in place: the archive and what is left of it go
        if let Err(e) = std::fs::remove_dir_all(&dir) {
            diagnostic!("{}: {} not cleaned up: {e}", self.id, fwd(&dir));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experiment_needs_exact_release_and_matching_executable() {
        let parent = std::env::temp_dir().join(format!("crest-experiment-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root = parent.join("v1.0.0-alpha.1");
        let host = root.join(crate::crest::INSTALL_DIR).join(crate::crest::HOST_EXE);
        std::fs::create_dir_all(host.parent().unwrap()).unwrap();
        std::fs::write(root.join("current.json"), r#"{"tag":"v1.0.0-alpha.1"}"#).unwrap();
        let tag = "v1.0.0-alpha.1";
        let digest = "ab".repeat(32);
        std::fs::write(root.join("archive.sha256"), &digest).unwrap();
        assert!(verify_experiment("crest", tag, &root, &digest).is_err());
        std::fs::write(host, b"test").unwrap();
        assert!(verify_experiment("crest", tag, &root, &digest).is_ok());
        assert!(verify_experiment("crest", "v1.0.0-alpha.2", &root, &digest).is_err());
        assert!(verify_experiment("ceus", tag, &root, &digest).is_err());
        assert!(verify_experiment("crest", tag, &root, &"cd".repeat(32)).is_err());
        std::fs::remove_dir_all(parent).unwrap();
    }
}
