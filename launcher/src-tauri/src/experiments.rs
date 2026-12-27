// SPDX-License-Identifier: GPL-3.0-or-later
//! Experimental builds are opt-in per game. Keep all paths fixed until the launcher restarts.
use crate::gh_product::{self, GhRelease, Latest};
use crate::releases::Version;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::AppHandle;

const GAMES: [(&str, &str); 4] = [
    ("recompia", "Recompia"),
    ("zonith", "Zonith"),
    ("crest", "Crest"),
    ("ceus", "Ceus"),
];
const ALPHA: &str = "coop-4p-alpha.1";
const FOUR: &str = "four-player-coop";
const MARKER: &str = "<!-- launcher-experiment:";

fn product(game: &str) -> Result<&'static str, String> {
    GAMES
        .iter()
        .find(|(id, _)| *id == game)
        .map(|(_, name)| *name)
        .ok_or_else(|| "Unknown game.".into())
}

fn version() -> &'static str {
    let v = env!("CARGO_PKG_VERSION");
    if cfg!(debug_assertions) && v == "0.1.1" {
        "1.2.0"
    } else {
        v
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Selection {
    pub tag: String,
    pub features: Vec<String>,
    pub min_launcher: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirements {
    game: String,
    min_launcher: String,
    features: Vec<String>,
}

#[derive(Serialize)]
pub struct Choice {
    tag: String,
    name: String,
    min_launcher: String,
    features: Vec<String>,
    reason: Option<String>,
}

#[derive(Serialize)]
pub struct Catalog {
    active: Option<Selection>,
    choices: Vec<Choice>,
    error: Option<String>,
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 160
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

fn valid_tag(tag: &str) -> bool {
    safe_name(tag)
        && tag.len() <= 80
        && !tag.contains("..")
        && (tag == ALPHA || (tag.contains('-') && Version::parse(tag).is_some()))
}

fn compatible(
    game: &str,
    tag: &str,
    features: &[String],
    min: &str,
    current: &str,
) -> Result<(), String> {
    if !valid_tag(tag) {
        return Err("Invalid experiment version.".into());
    }
    let four_player = game == "recompia" && features == [FOUR];
    if tag == ALPHA && !four_player {
        return Err("Incorrect four-player package.".into());
    }
    if !features.is_empty() && !four_player {
        return Err(
            "This test needs launcher features that are unavailable in this version.".into(),
        );
    }
    if game == "crest" && !crate::crest::hosts(tag)
        || game == "ceus" && !crate::releases::is_newer(tag, "0.27.3")
    {
        return Err("This build predates launcher support for this game.".into());
    }
    let required = Version::parse(min).ok_or("Invalid launcher requirement.")?;
    if Version::parse(current).is_none_or(|v| v < required) {
        return Err(format!(
            "Update the launcher to {min} or later to try this build."
        ));
    }
    Ok(())
}

fn base(game: &str) -> Result<PathBuf, String> {
    product(game)?;
    Ok(crate::paths::local_data_dir()
        .ok_or("No local launcher folder.")?
        .join("experiments")
        .join(game))
}

pub fn install_dir(game: &str, tag: &str) -> Result<PathBuf, String> {
    if !valid_tag(tag) {
        return Err("Invalid experiment version.".into());
    }
    Ok(base(game)?.join(tag))
}

fn verify(game: &str, s: &Selection) -> Result<(), String> {
    compatible(game, &s.tag, &s.features, &s.min_launcher, version())?;
    let dir = install_dir(game, &s.tag)?;
    if game == "recompia" {
        crate::experiment_install::verify(&dir, &s.sha256)?;
        let manifest = std::fs::read(dir.join("experiment.json")).map_err(|e| e.to_string())?;
        check_manifest(s, &manifest)
    } else {
        crate::gh_product_job::verify_experiment(game, &s.tag, &dir, &s.sha256)
    }
}

fn check_manifest(s: &Selection, manifest: &[u8]) -> Result<(), String> {
    let m: serde_json::Value = serde_json::from_slice(manifest).map_err(|e| e.to_string())?;
    if m["game"] != "recompia"
        || m["tag"] != s.tag
        || m["min_launcher"] != s.min_launcher
        || m["features"] != serde_json::json!(s.features)
    {
        return Err("This package does not match the selected launcher features.".into());
    }
    Ok(())
}

fn load(game: &str) -> Result<Option<Selection>, String> {
    let bytes = match std::fs::read(base(game)?.join("selection.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let saved: Option<Selection> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if let Some(s) = &saved {
        verify(game, s)?;
    }
    Ok(saved)
}

fn snapshot(game: &str) -> Result<Option<Selection>, String> {
    static ACTIVE: OnceLock<[Result<Option<Selection>, String>; 4]> = OnceLock::new();
    let idx = GAMES
        .iter()
        .position(|(id, _)| *id == game)
        .ok_or("Unknown game.")?;
    ACTIVE.get_or_init(|| GAMES.map(|(id, _)| load(id)))[idx].clone()
}

pub fn active(game: &str) -> Option<Selection> {
    snapshot(game).ok().flatten()
}

pub fn root(game: &str) -> Option<PathBuf> {
    install_dir(game, &active(game)?.tag).ok()
}

pub fn has(game: &str, feature: &str) -> bool {
    active(game).is_some_and(|s| s.features.iter().any(|f| f == feature))
}

fn requirements(game: &str, release: &GhRelease) -> Option<Requirements> {
    if !release.prerelease || release.draft || !valid_tag(&release.tag_name) {
        return None;
    }
    let body = release.body.as_deref()?;
    let (_, tail) = body.split_once(MARKER)?;
    if tail.contains(MARKER) {
        return None;
    }
    let parsed: Requirements = serde_json::from_str(tail.split_once("-->")?.0.trim()).ok()?;
    (parsed.game == game).then_some(parsed)
}

fn package(game: &str, r: &GhRelease, req: &Requirements) -> Result<Latest, String> {
    compatible(
        game,
        &r.tag_name,
        &req.features,
        &req.min_launcher,
        version(),
    )?;
    let name = product(game)?;
    let mut assets = r.assets.iter().filter(|a| {
        if game == "recompia" {
            if r.tag_name == ALPHA {
                return cfg!(all(windows, target_arch = "x86_64"))
                    && a.name == "Recompia-4P-alpha.1-windows-x64.zip";
            }
            return cfg!(all(windows, target_arch = "x86_64"))
                && a.name
                    == format!(
                        "Recompia-{}-windows-x64.zip",
                        r.tag_name.trim_start_matches('v')
                    );
        }
        crate::gh_product_job::experiment_suffix(game).is_some_and(|suffix| {
            if game == "ceus" {
                a.name == format!("Ceus-{}{suffix}", r.tag_name.trim_start_matches('v'))
            } else {
                a.name.ends_with(suffix)
            }
        })
    });
    let asset = assets.next().ok_or("No package for this platform.")?;
    if assets.next().is_some()
        || !safe_name(&asset.name)
        || asset.size == 0
        || asset.browser_download_url
            != format!(
                "https://github.com/Dittobyte/{name}/releases/download/{}/{}",
                r.tag_name, asset.name
            )
    {
        return Err("Invalid or ambiguous experimental package.".into());
    }
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(gh_product::parse_digest)
        .ok_or("Missing package checksum.")?;
    Ok(Latest {
        tag: r.tag_name.clone(),
        name: r.title(name),
        date: r.published_at.clone().unwrap_or_default(),
        url: r.html_url.clone(),
        asset: asset.name.clone(),
        size: asset.size,
        download_url: asset.browser_download_url.clone(),
        sha256,
    })
}

// Never activate from an offline cache. A withdrawn experiment cannot be selected again.
fn releases(game: &str) -> Result<Vec<GhRelease>, String> {
    let name = product(game)?;
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("PKP_EXPERIMENT_FIXTURE") {
        let file = PathBuf::from(dir).join(format!("{game}.json"));
        return gh_product::parse_releases(&std::fs::read(file).map_err(|e| e.to_string())?);
    }
    let response = ureq::get(&format!(
        "https://api.github.com/repos/Dittobyte/{name}/releases?per_page=50"
    ))
    .timeout(std::time::Duration::from_secs(30))
    .set("User-Agent", &crate::releases::user_agent(version()))
    .set("Accept", "application/vnd.github+json")
    .call()
    .map_err(|_| "Could not check experimental versions. Stable is still available.")?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(8 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    gh_product::parse_releases(&bytes)
}

#[tauri::command]
pub async fn experiment_catalog(game: String) -> Result<Catalog, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let name = product(&game)?;
        let selected = snapshot(&game);
        let list = releases(&game);
        let error = selected
            .as_ref()
            .err()
            .map(|why| format!("Using Stable because the selected build is unavailable. {why}"))
            .or_else(|| list.as_ref().err().cloned());
        let choices = list
            .unwrap_or_default()
            .iter()
            .filter_map(|r| {
                let req = requirements(&game, r)?;
                let reason = package(&game, r, &req).err();
                Some(Choice {
                    tag: r.tag_name.clone(),
                    name: r.title(name),
                    min_launcher: req.min_launcher,
                    features: req.features,
                    reason,
                })
            })
            .collect();
        Ok(Catalog {
            active: selected.unwrap_or_default(),
            choices,
            error,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn save(game: &str, selected: Option<&Selection>) -> Result<(), String> {
    let dir = base(game)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::settings::write_atomic(
        &dir.join("selection.json"),
        &serde_json::to_string(&selected).map_err(|e| e.to_string())?,
    )
}

#[tauri::command]
pub async fn switch_experiment(app: AppHandle, game: String, tag: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        static SWITCH: Mutex<()> = Mutex::new(());
        let _lock = SWITCH
            .try_lock()
            .map_err(|_| "A game version is already changing.")?;
        product(&game)?;
        if let Some(why) = crate::single_instance::busy_reason_for_restart(&app) {
            return Err(why);
        }
        let old = active(&game);
        let selected = if tag.is_empty() {
            None
        } else {
            if old.as_ref().is_some_and(|s| s.tag == tag) {
                return Ok(());
            }
            let root = install_dir(&game, &tag)?;
            let release = releases(&game)?
                .into_iter()
                .find(|r| r.tag_name == tag)
                .ok_or("This test is no longer available.")?;
            let req = requirements(&game, &release)
                .ok_or("This test has no compatible release information.")?;
            let asset = package(&game, &release, &req)?;
            let s = Selection {
                tag,
                features: req.features,
                min_launcher: req.min_launcher,
                sha256: asset.sha256.clone(),
            };
            if game == "recompia" {
                crate::experiment_install::install(
                    &root,
                    &asset.download_url,
                    &asset.sha256,
                    asset.size,
                )?;
            } else {
                crate::gh_product_job::install_experiment(app.clone(), &game, asset, &root)?;
            }
            verify(&game, &s)?;
            Some(s)
        };
        if let Some(why) = crate::single_instance::busy_reason_for_restart(&app) {
            return Err(why);
        }
        save(&game, selected.as_ref())?;
        if let Err(e) = crate::single_instance::restart_launcher(app) {
            save(&game, old.as_ref())?;
            return Err(e);
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn safe_isolated_versions_only() {
        for bad in [
            "..",
            "..\\escape",
            "v1.0.0-beta/1",
            "v1.2.3-alpha:1",
            "v1.0.0",
            "con",
            "",
        ] {
            assert!(!valid_tag(bad));
        }
        assert!(valid_tag("v1.0.0-beta.1"));
        assert!(product("../ceus").is_err());
        assert!(valid_tag(ALPHA));
    }

    #[test]
    fn capabilities_are_bound_to_the_correct_game_and_version() {
        let features = vec![FOUR.to_owned()];
        assert!(compatible("recompia", ALPHA, &features, "1.2.0", "1.2.0").is_ok());
        assert!(compatible("recompia", ALPHA, &features, "1.2.0", "1.1.1").is_err());
        assert!(compatible("ceus", ALPHA, &features, "1.2.0", "1.2.0").is_err());
        assert!(compatible("ceus", "v0.30.0-beta.1", &[], "1.2.0", "1.2.0").is_ok());
        assert!(compatible("recompia", ALPHA, &[], "1.2.0", "1.2.0").is_err());
        assert!(compatible(
            "zonith",
            "v1.0.0-beta.1",
            &["future".into()],
            "1.2.0",
            "1.2.0"
        )
        .is_err());
    }

    #[test]
    fn later_recompia_tests_can_request_existing_features() {
        let features = [FOUR.to_owned()];
        let tag = "v0.29.0-alpha.2";
        assert!(compatible("recompia", tag, &features, "1.2.0", "1.2.0").is_ok());
        assert!(compatible("recompia", tag, &features, "1.3.0", "1.2.0").is_err());
        assert!(compatible("ceus", tag, &features, "1.2.0", "1.2.0").is_err());
        assert!(compatible("recompia", tag, &["future".into()], "1.2.0", "1.2.0").is_err());
    }

    #[test]
    fn catalog_never_adopts_drafts_or_other_games() {
        let mut release: GhRelease = serde_json::from_value(json!({
            "tag_name": ALPHA, "prerelease":true,
            "body":format!("{} {} -->", MARKER,json!({"game":"recompia","features":[FOUR],"min_launcher":"1.2.0"}))
        })).unwrap();
        let req = requirements("recompia", &release).unwrap();
        assert!(package("recompia", &release, &req).is_err());
        assert!(requirements("ceus", &release).is_none());
        release.draft = true;
        assert!(requirements("recompia", &release).is_none());
        release.draft = false;
        release.prerelease = false;
        assert!(requirements("recompia", &release).is_none());
    }

    #[test]
    fn installed_manifest_must_agree_with_release() {
        let s = Selection {
            tag: ALPHA.into(),
            features: vec![FOUR.into()],
            min_launcher: "1.2.0".into(),
            sha256: "a".repeat(64),
        };
        let mut m = json!({"game":"recompia","tag":ALPHA,"features":[FOUR],"min_launcher":"1.2.0"});
        assert!(check_manifest(&s, &serde_json::to_vec(&m).unwrap()).is_ok());
        m["features"] = json!([]);
        assert!(check_manifest(&s, &serde_json::to_vec(&m).unwrap()).is_err());
    }

    // Each process takes one immutable snapshot. Exercise an actual restart with
    // a private launcher directory, without mutating the test runner's environment.
    #[cfg(debug_assertions)]
    #[test]
    fn independent_game_pins_across_restart() {
        use std::{env, fs, process::Command};
        const PHASE: &str = "PKP_TEST_GAME_PINS_PHASE";
        const CEUS: &str = "v0.30.0-beta.1";
        if let Some(phase) = env::var_os(PHASE) {
            let local = PathBuf::from(env::var_os("PKP_LAUNCHER_LOCAL").unwrap());
            assert_eq!(crate::paths::local_data_dir().unwrap(), local);
            let put = |path: PathBuf, data: &str| {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::File::create_new(&path).unwrap();
                fs::write(path, data).unwrap();
            };
            let first = phase == "both";
            if first {
                let game = install_dir("recompia", ALPHA).unwrap();
                let ceus = install_dir("ceus", CEUS).unwrap();
                assert_ne!(game, ceus);
                for file in [
                    "pkp_rt.dll",
                    "recompia_server_rt.dll",
                    "recompia_world_rt.dll",
                    "tools/build/pkp_coop.py",
                    "tools/build/sdk/recompia_server_rt.lib",
                    "tools/build/sdk/recompia_world_rt.lib",
                    "tools/build/recomp/games/pkp/server_bag_owner_300.py",
                    "tools/build/recomp/games/pkp/server_talk_storage_300.py",
                ] {
                    put(game.join(file), "fixture");
                }
                put(game.join("experiment.json"), &json!({
                    "game": "recompia", "tag": ALPHA, "features": [FOUR], "min_launcher": "1.2.0"
                }).to_string());
                let exe = if cfg!(windows) {
                    "Ceus.exe"
                } else {
                    "Ceus.AppImage"
                };
                put(ceus.join("versions").join(CEUS).join(exe), "fixture");
                put(ceus.join("current.json"), &json!({"tag": CEUS}).to_string());
                put(game.join(".recompia-experiment.sha256"), &"a".repeat(64));
                put(ceus.join("archive.sha256"), &"b".repeat(64));
                for (id, tag, features, digest) in [
                    ("recompia", ALPHA, vec![FOUR.to_owned()], "a"),
                    ("ceus", CEUS, vec![], "b"),
                ] {
                    save(
                        id,
                        Some(&Selection {
                            tag: tag.into(),
                            features,
                            min_launcher: "1.2.0".into(),
                            sha256: digest.repeat(64),
                        }),
                    )
                    .unwrap();
                }
            }
            assert_eq!(has("recompia", FOUR), first);
            assert_eq!(root("recompia").is_some(), first);
            assert_eq!(active("ceus").unwrap().tag, CEUS);
            assert_eq!(
                root("ceus").unwrap(),
                local.join("experiments/ceus").join(CEUS)
            );
            assert!(!has("ceus", FOUR));
            assert!(root("zonith").is_none() && root("crest").is_none());
            if first {
                save("recompia", None).unwrap();
                assert!(has("recompia", FOUR));
            }
            return;
        }

        let dir = env::temp_dir().join(format!(
            "launcher-pins-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        for phase in ["both", "ceus-only"] {
            let status = Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "experiments::tests::independent_game_pins_across_restart",
                    "--nocapture",
                ])
                .env("PKP_LAUNCHER_LOCAL", &dir)
                .env(PHASE, phase)
                .status()
                .unwrap();
            assert!(status.success());
            let selected = fs::read(dir.join("experiments/recompia/selection.json")).unwrap();
            assert_eq!(selected, b"null");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
