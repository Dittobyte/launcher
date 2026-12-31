// SPDX-License-Identifier: GPL-3.0-or-later
//! Mod loader updater for every game distributed via GitHub Releases (Modtopia for Recompia, Ceus Mod Loader for Ceus,
//! and any future game added as one `ComponentSpec` entry in `ALL`).
//!
//! Pure spec types, numeric version comparison, release discovery (`Latest` and `Prefixed` with pagination + ETag),
//! asset verification, and offline startup activation live here. Runtime state, locking, progress events, and Tauri
//! commands live in `components_cmds.rs`.

use serde::{Deserialize, Serialize};
use std::any::Any;
use std::cmp::Ordering;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::AppHandle;

use crate::gh_product::{self, GhRelease, Latest};
use crate::gh_product_job::PageResp;

const RELEASE_LIMIT: u64 = 4 << 20;
const VERSIONS_DIR: &str = "versions";
const CURRENT_FILE: &str = "current.json";
const CACHE_FILE: &str = "check-cache.json";

/// Where a mod loader's releases live on GitHub.
pub enum ReleaseSource {
    /// Single `/releases/latest` endpoint.
    Latest { url: &'static str },
    /// Shared repository `/releases`: newest stable (non-draft, non-prerelease) release whose tag starts with `tag_prefix`.
    Prefixed { repo: &'static str, tag_prefix: &'static str },
}

/// Description of one game's auto-updated mod loader. Adding a loader for another game takes one spec here and in `ALL`.
pub struct ComponentSpec {
    pub id: &'static str,
    pub game_id: &'static str,
    pub name: &'static str,
    pub source: ReleaseSource,
    /// When `Some`, assets must match `<prefix><version><suffix>` (e.g. `ceus-modloader-0.2.0-windows-x64.zip`).
    /// When `None`, assets match by `suffix` in priority order.
    pub asset_prefix: Option<&'static str>,
    pub asset_suffixes: &'static [&'static str],
    pub platform_supported: bool,
    /// When true, do not check or download until `is_game_installed` returns true.
    pub require_game_installed: bool,
    pub is_game_installed: fn(game_dir: &Path) -> bool,
    pub is_game_busy: fn(app: &AppHandle) -> bool,
    pub try_lock_game: fn(app: &AppHandle) -> Result<Box<dyn Any + Send>, String>,
    pub installed_version: fn(root: &Path, game_dir: &Path) -> Option<String>,
    /// Runs synchronously at startup for any cached version and after a new version is unpacked.
    pub on_installed: fn(version_dir: &Path, game_dir: &Path, tag: &str) -> Result<(), String>,
}

/// Registered mod loaders across all games.
pub const ALL: &[&ComponentSpec] = &[
    &crate::modtopia_component::SPEC,
    &crate::ceus_component::SPEC,
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct InstalledRecord {
    pub tag: String,
    pub asset: String,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub(crate) struct CheckCache {
    pub etag: Option<String>,
    pub release: Option<GhRelease>,
}

/// Snapshot sent to the front end for each registered mod loader.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ComponentStatus {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub applicable: bool,
    pub installed_version: Option<String>,
    pub available_version: Option<String>,
    pub available_tag: Option<String>,
    pub release_url: Option<String>,
    /// "idle" | "checking" | "up_to_date" | "available" | "updating" | "deferred" | "failed"
    pub state: String,
    pub pct: Option<f64>,
    pub done: Option<u64>,
    pub total: Option<u64>,
    pub error: Option<String>,
}

/// Discrete event emitted when a mod loader finishes updating.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ComponentUpdated {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub from: Option<String>,
    pub to: String,
    pub url: Option<String>,
}

pub(crate) enum FetchOutcome {
    NotModified,
    Found { release: Option<GhRelease>, etag: Option<String> },
}

/// Parses a numeric version (`0.10.0`, `v1.2`, `0.2.0-rc.1`, ignoring `+build`) for numeric comparison.
pub fn parse_version(raw: &str) -> Option<(u64, u64, u64, Vec<String>)> {
    let s = raw.trim();
    let s = s.strip_prefix('v').or_else(|| s.strip_prefix('V')).unwrap_or(s);
    let s = s.split('+').next()?;
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut nums = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        nums[i] = p.parse().ok()?;
    }
    let pre = match pre {
        None => Vec::new(),
        Some(p) => {
            let ids: Vec<String> = p.split('.').map(str::to_string).collect();
            if ids.iter().any(|id| id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
                return None;
            }
            ids
        }
    };
    Some((nums[0], nums[1], nums[2], pre))
}

/// Compares two version strings numerically (`0.10.0` > `0.9.0`). Returns `None` if either is unparseable.
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    let (a0, a1, a2, ap) = parse_version(a)?;
    let (b0, b1, b2, bp) = parse_version(b)?;
    Some((a0, a1, a2).cmp(&(b0, b1, b2)).then_with(|| match (ap.is_empty(), bp.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            for (x, y) in ap.iter().zip(&bp) {
                let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(nx), Ok(ny)) => nx.cmp(&ny),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    _ => x.cmp(y),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            ap.len().cmp(&bp.len())
        }
    }))
}

pub fn is_version_newer(candidate: &str, installed: Option<&str>) -> bool {
    let Some(cur) = installed else {
        return parse_version(candidate).is_some();
    };
    compare_versions(candidate, cur) == Some(Ordering::Greater)
}

/// Extracts the normalized version string from a release tag according to `spec.source`.
pub fn tag_version(spec: &ComponentSpec, tag: &str) -> Option<String> {
    let raw = match spec.source {
        ReleaseSource::Latest { .. } => tag.trim().strip_prefix(['v', 'V']).unwrap_or(tag.trim()),
        ReleaseSource::Prefixed { tag_prefix, .. } => tag.trim().strip_prefix(tag_prefix)?,
    };
    parse_version(raw)?;
    Some(raw.to_string())
}

pub fn component_root(spec: &ComponentSpec) -> Option<PathBuf> {
    #[cfg(test)]
    let root = Some(std::env::temp_dir().join(format!("recompia-components-{}", std::process::id())));
    #[cfg(not(test))]
    let root = crate::paths::local_data_dir();
    root.map(|d| d.join("components").join(spec.id))
}

pub fn read_current(root: &Path) -> Option<InstalledRecord> {
    let rec: InstalledRecord = serde_json::from_str(&fs::read_to_string(root.join(CURRENT_FILE)).ok()?).ok()?;
    (!rec.tag.is_empty() && !rec.sha256.is_empty()).then_some(rec)
}

pub fn write_current(root: &Path, rec: &InstalledRecord) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| format!("Cannot create {}: {e}", root.display()))?;
    let json = serde_json::to_string_pretty(rec).map_err(|e| e.to_string())?;
    crate::fsutil::write_atomic(&root.join(CURRENT_FILE), format!("{json}\n").as_bytes())
        .map_err(|_| format!("Cannot write {}", root.join(CURRENT_FILE).display()))
}

pub(crate) fn read_cache(root: &Path) -> CheckCache {
    fs::read_to_string(root.join(CACHE_FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub(crate) fn write_cache(root: &Path, cache: &CheckCache) {
    if fs::create_dir_all(root).is_ok() {
        if let Ok(json) = serde_json::to_string(cache) {
            let _ = crate::fsutil::write_atomic(&root.join(CACHE_FILE), json.as_bytes());
        }
    }
}

pub fn version_dir_for(root: &Path, tag: &str) -> PathBuf {
    root.join(VERSIONS_DIR).join(gh_product::safe_tag(tag))
}

pub fn active_version_dir(root: &Path) -> Option<(PathBuf, InstalledRecord)> {
    let rec = read_current(root)?;
    let dir = version_dir_for(root, &rec.tag);
    dir.is_dir().then_some((dir, rec))
}

pub(crate) fn spec_applicable(spec: &ComponentSpec, game_dir: &Path) -> bool {
    spec.platform_supported && (!spec.require_game_installed || (spec.is_game_installed)(game_dir))
}

/// Parses a single `/releases/latest` JSON payload; refuses drafts and prereleases.
pub fn parse_latest_release(body: &[u8]) -> Result<GhRelease, String> {
    let r: GhRelease = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    if r.draft || r.prerelease {
        return Err("Latest release payload is draft or prerelease".into());
    }
    Ok(r)
}

/// Picks the newest stable (non-draft, non-prerelease) release whose tag matches `spec` and has a verified platform asset.
pub fn pick_newest_prefixed(spec: &ComponentSpec, list: &[GhRelease]) -> Option<GhRelease> {
    list.iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let ver = tag_version(spec, &r.tag_name)?;
            pick_asset_for(spec, r)?;
            Some((r, ver))
        })
        .max_by(|(_, a), (_, b)| compare_versions(a, b).unwrap_or(Ordering::Equal))
        .map(|(r, _)| r.clone())
}

/// Selects the highest-priority verified asset matching `spec` with non-empty URL, positive size, and `sha256:` digest.
pub fn pick_asset_for(spec: &ComponentSpec, release: &GhRelease) -> Option<Latest> {
    let ver = tag_version(spec, &release.tag_name)?;
    for suffix in spec.asset_suffixes {
        let exact = spec.asset_prefix.map(|p| format!("{p}{ver}{suffix}"));
        if let Some(found) = release.assets.iter().find_map(|a| {
            let name_ok = match exact.as_deref() {
                Some(want) => a.name == want,
                None => a.name.ends_with(suffix),
            };
            if !name_ok || a.browser_download_url.is_empty() || a.size == 0 {
                return None;
            }
            let sha256 = gh_product::parse_digest(a.digest.as_deref()?)?;
            Some(Latest {
                tag: release.tag_name.clone(),
                name: release.title(spec.name),
                date: release.published_at.clone().unwrap_or_default(),
                url: release.html_url.clone(),
                asset: a.name.clone(),
                size: a.size,
                download_url: a.browser_download_url.clone(),
                sha256,
            })
        }) {
            return Some(found);
        }
    }
    None
}

pub fn prune_old_versions(root: &Path, keep_tag: &str) {
    let keep = gh_product::safe_tag(keep_tag);
    let versions = root.join(VERSIONS_DIR);
    let Ok(entries) = fs::read_dir(&versions) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.file_name().and_then(|n| n.to_str()) == Some(keep.as_str()) {
            continue;
        }
        let _ = fs::remove_dir_all(p);
    }
}

pub(crate) fn fetch_release(spec: &ComponentSpec, etag: Option<&str>, app_version: &str) -> Result<FetchOutcome, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(20))
        .user_agent(&crate::releases::user_agent(app_version))
        .build();
    match spec.source {
        ReleaseSource::Latest { url } => {
            let mut req = agent.get(url).set("Accept", "application/vnd.github+json");
            if let Some(t) = etag.filter(|s| !s.is_empty()) {
                req = req.set("If-None-Match", t);
            }
            match req.call() {
                Ok(r) if r.status() == 304 => Ok(FetchOutcome::NotModified),
                Ok(r) => {
                    let next_etag = r.header("etag").map(str::to_string);
                    let mut body = Vec::new();
                    r.into_reader()
                        .take(RELEASE_LIMIT)
                        .read_to_end(&mut body)
                        .map_err(|e| format!("reading release JSON failed: {e}"))?;
                    let rel = parse_latest_release(&body)?;
                    Ok(FetchOutcome::Found { release: Some(rel), etag: next_etag })
                }
                Err(ureq::Error::Status(404, _)) => Ok(FetchOutcome::Found { release: None, etag: None }),
                Err(e) => Err(format!("Could not reach GitHub: {e}")),
            }
        }
        ReleaseSource::Prefixed { repo, tag_prefix } => {
            let first_url = format!("https://api.github.com/repos/{repo}/releases?per_page=100");
            let fetched = fetch_prefixed_pages(&first_url, etag, tag_prefix, |url, tag| {
                let mut req = agent.get(url).set("Accept", "application/vnd.github+json");
                if let Some(t) = tag.filter(|s| !s.is_empty()) {
                    req = req.set("If-None-Match", t);
                }
                match req.call() {
                    Ok(r) if r.status() == 304 => Ok(PageResp::NotModified),
                    Ok(r) => {
                        let next = r.header("link").and_then(crate::releases::next_link);
                        let etag = r.header("etag").map(str::to_string);
                        let mut body = Vec::new();
                        r.into_reader()
                            .take(RELEASE_LIMIT)
                            .read_to_end(&mut body)
                            .map_err(|e| format!("reading release JSON failed: {e}"))?;
                        Ok(PageResp::Body { body, etag, next })
                    }
                    Err(ureq::Error::Status(404, _)) => Ok(PageResp::Body { body: b"[]".to_vec(), etag: None, next: None }),
                    Err(e) => Err(format!("Could not reach GitHub: {e}")),
                }
            })?;
            match fetched {
                None => Ok(FetchOutcome::NotModified),
                Some((list, next_etag)) => Ok(FetchOutcome::Found {
                    release: pick_newest_prefixed(spec, &list),
                    etag: next_etag,
                }),
            }
        }
    }
}

type PrefixedPages = Option<(Vec<GhRelease>, Option<String>)>;

/// Paginated fetch for a prefixed mod loader release list, testable offline.
pub(crate) fn fetch_prefixed_pages(
    first_url: &str,
    etag: Option<&str>,
    tag_prefix: &'static str,
    mut get: impl FnMut(&str, Option<&str>) -> Result<PageResp, String>,
) -> Result<PrefixedPages, String> {
    let pred_check = |r: &GhRelease| !r.draft && !r.prerelease && r.tag_name.starts_with(tag_prefix);
    let PageResp::Body { body, etag: first_etag, mut next } = get(first_url, etag)? else {
        return Ok(None);
    };
    let mut all = gh_product::parse_releases(&body)?;
    if all.iter().any(pred_check) || next.is_none() {
        return Ok(Some((all, first_etag)));
    }
    for _ in 1..10 {
        let Some(url) = next.take() else { break };
        let PageResp::Body { body: page_body, next: page_next, .. } = get(&url, None)? else {
            break;
        };
        let page_list = gh_product::parse_releases(&page_body)?;
        let hit = page_list.iter().any(pred_check);
        all.extend(page_list);
        if hit {
            break;
        }
        next = page_next;
    }
    Ok(Some((all, first_etag)))
}

/// Synchronously activates already-downloaded component versions at launcher startup (works offline).
pub fn init_all(game_dir: &Path) {
    for spec in ALL {
        if !spec_applicable(spec, game_dir) {
            continue;
        }
        let Some(root) = component_root(spec) else { continue };
        let Some((dir, rec)) = active_version_dir(&root) else { continue };
        if let Err(e) = (spec.on_installed)(&dir, game_dir, &rec.tag) {
            diagnostic!("component {} ({}) activation failed: {e}", spec.id, rec.tag);
        }
        prune_old_versions(&root, &rec.tag);
    }
    let _ = crate::components_cmds::snapshot_all(game_dir);
}

pub use crate::components_cmds::{check_all_async, on_game_closed, on_game_idle};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HEX_A: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const HEX_B: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    fn temp_dir(name: &str) -> PathBuf {
        let dir = crate::fsutil::temp_beside(&std::env::temp_dir().join(format!("recompia-comp-{name}")));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn compares_versions_numerically() {
        assert_eq!(compare_versions("0.10.0", "0.9.0"), Some(Ordering::Greater));
        assert_eq!(compare_versions("v0.10.0", "0.9.9"), Some(Ordering::Greater));
        assert_eq!(compare_versions("1.0.0", "0.99.99"), Some(Ordering::Greater));
        assert_eq!(compare_versions("0.2.0", "0.2.0"), Some(Ordering::Equal));
        assert_eq!(compare_versions("0.2", "0.2.0"), Some(Ordering::Equal));
        assert_eq!(compare_versions("0.2.0", "0.2.0-rc.1"), Some(Ordering::Greater));
        assert!(is_version_newer("0.10.0", Some("0.9.0")));
        assert!(!is_version_newer("0.9.0", Some("0.10.0")));
        assert!(!is_version_newer("0.9.0", Some("0.9.0")));
        assert!(is_version_newer("0.1.0", None));
        assert!(!is_version_newer("not-a-ver", None));
    }

    #[test]
    fn picks_platform_asset_before_data_fallback_and_requires_digest() {
        let body = json!({
            "tag_name": "v0.13.0",
            "html_url": "https://github.com/Dittobyte/modtopia/releases/tag/v0.13.0",
            "assets": [
                {"name": "modtopia-data.zip", "size": 100, "browser_download_url": "https://example/data.zip", "digest": format!("sha256:{HEX_A}")},
                {"name": "modtopia-windows-x64.zip", "size": 200, "browser_download_url": "https://example/win.zip", "digest": format!("sha256:{HEX_B}")}
            ]
        });
        let rel = parse_latest_release(body.to_string().as_bytes()).unwrap();
        let chosen = pick_asset_for(&crate::modtopia_component::SPEC, &rel).unwrap();
        if cfg!(windows) {
            assert_eq!(chosen.asset, "modtopia-windows-x64.zip");
            assert_eq!(chosen.sha256, HEX_B);
        } else {
            assert_eq!(chosen.asset, "modtopia-data.zip");
        }

        let no_digest = json!({
            "tag_name": "v0.13.0",
            "assets": [{"name": "modtopia-data.zip", "size": 100, "browser_download_url": "https://example/data.zip"}]
        });
        let rel2 = parse_latest_release(no_digest.to_string().as_bytes()).unwrap();
        assert!(pick_asset_for(&crate::modtopia_component::SPEC, &rel2).is_none());
    }

    #[test]
    fn prefixed_ceus_spec_picks_newest_numeric_modloader_release_only() {
        let suffix = if cfg!(windows) { "-windows-x64.zip" } else { "-linux-x64.tar.gz" };
        let body = json!([
            {"tag_name": "v0.29.0", "assets": [{"name": format!("Ceus-0.29.0{suffix}"), "size": 100, "browser_download_url": "https://example/ceus", "digest": format!("sha256:{HEX_A}")}]},
            {"tag_name": "modloader-v0.9.0", "html_url": "https://github.com/Dittobyte/Ceus/releases/tag/modloader-v0.9.0",
             "assets": [{"name": format!("ceus-modloader-0.9.0{suffix}"), "size": 100, "browser_download_url": "https://example/ml9", "digest": format!("sha256:{HEX_A}")}]},
            {"tag_name": "modloader-v0.10.0", "html_url": "https://github.com/Dittobyte/Ceus/releases/tag/modloader-v0.10.0",
             "assets": [{"name": format!("ceus-modloader-0.10.0{suffix}"), "size": 120, "browser_download_url": "https://example/ml10", "digest": format!("sha256:{HEX_B}")}]},
            {"tag_name": "modloader-v0.11.0-rc.1", "prerelease": true,
             "assets": [{"name": format!("ceus-modloader-0.11.0-rc.1{suffix}"), "size": 120, "browser_download_url": "https://example/ml11", "digest": format!("sha256:{HEX_B}")}]}
        ]);
        let list = gh_product::parse_releases(body.to_string().as_bytes()).unwrap();
        let best = pick_newest_prefixed(&crate::ceus_component::SPEC, &list).unwrap();
        assert_eq!(best.tag_name, "modloader-v0.10.0");
        assert_eq!(tag_version(&crate::ceus_component::SPEC, &best.tag_name).as_deref(), Some("0.10.0"));

        let game_only = gh_product::parse_releases(json!([{"tag_name": "v0.29.0", "assets": []}]).to_string().as_bytes()).unwrap();
        assert!(pick_newest_prefixed(&crate::ceus_component::SPEC, &game_only).is_none());
    }

    #[test]
    fn prefixed_pagination_finds_modloader_release_behind_many_game_releases_and_uses_etag() {
        let game_page: Vec<_> = (1..=100).map(|i| json!({"tag_name": format!("v0.{i}.0"), "assets": []})).collect();
        let page2 = vec![json!({"tag_name": "modloader-v0.2.0", "assets": []})];
        let mut seen = Vec::new();
        let (list, etag) = fetch_prefixed_pages(
            "https://api.github.com/repos/Dittobyte/Ceus/releases?per_page=100",
            Some("\"old\""),
            "modloader-v",
            |url, tag| {
                seen.push((url.to_string(), tag.map(str::to_string)));
                if url.ends_with("page=2") {
                    Ok(PageResp::Body { body: serde_json::to_vec(&page2).unwrap(), etag: None, next: None })
                } else {
                    Ok(PageResp::Body {
                        body: serde_json::to_vec(&game_page).unwrap(),
                        etag: Some("\"new\"".into()),
                        next: Some("https://api.github.com/repos/Dittobyte/Ceus/releases?per_page=100&page=2".into()),
                    })
                }
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(etag.as_deref(), Some("\"new\""));
        assert_eq!(seen.len(), 2);
        assert!(list.iter().any(|r| r.tag_name == "modloader-v0.2.0"));

        assert!(fetch_prefixed_pages(
            "https://api.github.com/repos/Dittobyte/Ceus/releases?per_page=100",
            Some("\"new\""),
            "modloader-v",
            |_, _| Ok(PageResp::NotModified),
        )
        .unwrap()
        .is_none());
    }

    #[test]
    fn rejects_draft_or_prerelease_payloads() {
        assert!(parse_latest_release(json!({"tag_name": "v1.0.0", "draft": true, "assets": []}).to_string().as_bytes()).is_err());
        assert!(parse_latest_release(json!({"tag_name": "v1.0.0-rc1", "prerelease": true, "assets": []}).to_string().as_bytes()).is_err());
    }

    #[test]
    fn current_roundtrip_and_version_pruning() {
        let root = temp_dir("prune");
        fs::create_dir_all(version_dir_for(&root, "v0.12.0")).unwrap();
        fs::create_dir_all(version_dir_for(&root, "v0.13.0")).unwrap();
        write_current(
            &root,
            &InstalledRecord {
                tag: "v0.13.0".into(),
                asset: "modtopia-data.zip".into(),
                sha256: HEX_A.into(),
            },
        )
        .unwrap();
        let (active, rec) = active_version_dir(&root).unwrap();
        assert_eq!(rec.tag, "v0.13.0");
        assert_eq!(active, version_dir_for(&root, "v0.13.0"));
        prune_old_versions(&root, "v0.13.0");
        assert!(!version_dir_for(&root, "v0.12.0").exists());
        assert!(version_dir_for(&root, "v0.13.0").is_dir());
        let _ = fs::remove_dir_all(root);
    }
}
