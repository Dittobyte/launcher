// SPDX-License-Identifier: GPL-3.0-or-later
//! Edit requested keys and clear unsupported frame modes. Ceus writes its own settings on exit, so take its job claim first.
use crate::ceus_cmds::{claim, data_dir};
use serde::Serialize;
use std::{collections::BTreeMap, fs, io, path::Path};
use tauri::AppHandle;

type Values = BTreeMap<String, String>;

#[derive(Serialize)]
pub struct CeusSettings {
    values: Values,
    fonts: Vec<String>,
}

// The runtime reads these filenames in fonts/ (runtime/hle/pl.c).
const FONTS: &[&str] = &[
    "nintendo_udsg-r_std_003",
    "nintendo_udsgr_std_003",
    "nintendo_ext_003",
    "nintendo_udsg-r_org_zh-cn_003",
    "nintendo_udsg-r_ext_zh-cn_003",
    "nintendo_udjxh-db_zh-tw_003",
    "nintendo_udsg-r_ko_003",
];

fn font(name: &str) -> bool {
    matches!(name.rsplit_once('.'), Some((stem, "ttf" | "bfttf")) if FONTS.contains(&stem))
}

fn font_files(dir: &Path) -> Result<Vec<String>, String> {
    if dir.is_symlink() {
        return Err("Choose a regular fonts folder.".into());
    }
    let mut names = vec![];
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if font(&name.to_ascii_lowercase())
            && entry.file_type().map_err(|e| e.to_string())?.is_file()
        {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn editable(k: &str) -> bool {
    let keys = "fullscreen aspect aspect_asked screen_mode_set menu_tip_seen video_recommended language launcher_language
        volume volume_v2 reverb movie_audio show_fps frame_rate fps60 fps60_lock framegen hud_decoupling aniso16 hdr hdr_peak_nits
        hdr_paper_white_nits vsync present_mode gpu_dynamic_vertex gpu_overlap gpu_straight_shaders gpu_xfb_mirror
        gpu_robust_access gpu_texture_prefetch gpu_prepare_shaders gpu_pages_outside operation_mode dynamic_res tex_hd
        shadow_resolution shadow_sharpness ambient_occlusion ambient_occlusion_strength indirect_light indirect_light_strength
        remaster remaster_water remaster_water_vibrance remaster_grass remaster_grass_wind remaster_grass_gust remaster_grass_speed
        remaster_grass_height remaster_grass_colour remaster_grass_vibrance remaster_grass_distance remaster_grass_ground water_reflections upscaler xess_quality antialias sharpening temporal_aa resolution battle_abxy_position xbox_attack_layout
        mouse_camera mouse_sens rumble rumble_strength controller_light background_input rstick_snap prompts menu_confirm
        screen_filter draw_distance fov";
    let slots = "a b x y lstick rstick l r zl zr plus minus left up right down";
    let includes = |list: &str, key: &str| list.split_whitespace().any(|v| v == key);
    includes(keys, k)
        || k.strip_prefix("bind_pad_")
            .is_some_and(|v| includes(slots, v))
        || k.strip_prefix("bind_key_").is_some_and(|v| {
            includes(slots, v)
                || includes(
                    "ls_up ls_down ls_left ls_right rs_up rs_down rs_left rs_right",
                    v,
                )
        })
        || k.strip_prefix("bind_mouse_")
            .is_some_and(|v| includes("left right middle x1 x2", v))
}

fn read_ini(dir: &Path) -> Result<String, String> {
    match fs::read_to_string(dir.join("ceus.ini")) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("Cannot read Ceus settings: {e}")),
    }
}

fn field(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once('=')?;
    editable(k.trim()).then_some((k.trim(), v.trim()))
}

fn locked(key: &str) -> bool {
    matches!(key, "fps60" | "fps60_lock" | "framegen")
}

fn enforce_frame_rate(text: &str, edits: &mut Values) {
    for (key, value) in text.lines().filter_map(field) {
        if locked(key) && value != "0" {
            edits.insert(key.into(), "0".into());
        }
    }
}

pub(crate) fn prepare_play(dir: &Path) -> Result<(), String> {
    let text = read_ini(dir)?;
    let mut edits = Values::new();
    enforce_frame_rate(&text, &mut edits);
    if !edits.is_empty() {
        crate::settings::write_atomic(&dir.join("ceus.ini"), &patch(&text, edits)?)?;
    }
    Ok(())
}

fn patch(text: &str, mut edits: Values) -> Result<String, String> {
    enforce_frame_rate(text, &mut edits);
    let mut output = String::new();
    for line in text.split_inclusive('\n') {
        if !field(line).is_some_and(|(k, _)| edits.contains_key(k)) {
            output.push_str(line);
        }
    }
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    for (key, value) in edits {
        if !editable(&key)
            || value.is_empty()
            || value.len() > 64
            || value.chars().any(char::is_control)
        {
            return Err("Invalid Ceus setting.".into());
        }
        if key == "gpu_prepare_shaders" && !matches!(value.as_str(), "auto" | "on" | "off") {
            return Err("Invalid Ceus setting.".into());
        }
        if matches!(
            key.as_str(),
            "remaster" | "remaster_water" | "remaster_grass" | "remaster_grass_ground"
        ) && !matches!(value.as_str(), "0" | "1")
        {
            return Err("Invalid Ceus setting.".into());
        }
        let remaster_range = match key.as_str() {
            "remaster_water_vibrance" | "remaster_grass_vibrance" => Some((0., 200., 5.)),
            "remaster_grass_wind" => Some((0., 2., 0.05)),
            "remaster_grass_gust" => Some((300., 2000., 50.)),
            "remaster_grass_speed" => Some((0., 300., 2.)),
            "remaster_grass_distance" => Some((8., 36., 1.)),
            "remaster_grass_height" => Some((50., 500., 5.)),
            _ => None,
        };
        if let Some((min, max, step)) = remaster_range {
            let n = value.parse::<f64>().map_err(|_| "Invalid Ceus setting.")?;
            let ticks = (n - min) / step;
            if !(min..=max).contains(&n) || (ticks - ticks.round()).abs() > 1e-8 {
                return Err("Invalid Ceus setting.".into());
            }
        }
        if key == "remaster_grass_colour"
            && !matches!(value.as_str(), "fresh" | "meadow" | "late_summer" | "dry")
        {
            return Err("Invalid Ceus setting.".into());
        }
        if key == "frame_rate" && !matches!(value.as_str(), "30" | "60") {
            return Err("Invalid Ceus setting.".into());
        }
        let value = if locked(&key) { "0" } else { &value };
        output.push_str(&format!("{key} = {value}\n"));
    }
    Ok(output)
}

fn snapshot(dir: &Path) -> Result<CeusSettings, String> {
    let values = read_ini(dir)?
        .lines()
        .filter_map(field)
        .map(|(k, v)| (k.into(), if locked(k) { "0" } else { v }.into()))
        .collect();
    let fonts = dir.join("fonts");
    Ok(CeusSettings {
        values,
        fonts: if fonts.exists() {
            font_files(&fonts)?
        } else {
            vec![]
        },
    })
}

#[tauri::command]
pub fn ceus_settings() -> Result<CeusSettings, String> {
    snapshot(&data_dir()?)
}

#[tauri::command]
pub async fn ceus_write_settings(app: AppHandle, edits: Values) -> Result<CeusSettings, String> {
    let _claim = claim(&app)?;
    let dir = data_dir()?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = patch(&read_ini(&dir)?, edits)?;
    crate::settings::write_atomic(&dir.join("ceus.ini"), &text)?;
    snapshot(&dir)
}

fn manage_fonts(dir: &Path, source: Option<&Path>) -> Result<(), String> {
    let dest = dir.join("fonts");
    if dest.is_symlink() {
        return Err("Ceus fonts must be stored in a regular folder.".into());
    }
    if let Some(src) = source {
        let names = font_files(src)?;
        if names.is_empty() {
            return Err(
                "No Switch fonts found. Choose the folder containing the .bfttf or .ttf files."
                    .into(),
            );
        }
        fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        for name in names {
            let from = src.join(&name);
            let size = fs::metadata(&from).map_err(|e| e.to_string())?.len();
            if !(12..=64 * 1024 * 1024).contains(&size) {
                return Err(format!("Invalid font size for {name}."));
            }
            let bytes = fs::read(&from).map_err(|e| e.to_string())?;
            crate::fsutil::write_atomic(&dest.join(name.to_ascii_lowercase()), &bytes)
                .map_err(|_| format!("Could not install {name}."))?;
        }
    } else if dest.exists() {
        for name in font_files(&dest)? {
            fs::remove_file(dest.join(name)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn ceus_fonts(app: AppHandle, folder: Option<String>) -> Result<CeusSettings, String> {
    let _claim = claim(&app)?;
    let dir = data_dir()?;
    manage_fonts(&dir, folder.as_deref().map(Path::new))?;
    snapshot(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_keeps_other_settings_and_replaces_duplicate_keys() {
        let text = "# custom\r\nmods_order = a|b\r\nvolume = 2\nvolume = 3\nbind_key_a = Keypad 0";
        let out = patch(text, Values::from([("volume".into(), "1.50".into())])).unwrap();
        assert_eq!(
            out,
            "# custom\r\nmods_order = a|b\r\nbind_key_a = Keypad 0\nvolume = 1.50\n"
        );
        for (k, v) in [
            ("mods_order", "a"),
            ("bind_pad_no", "east"),
            ("volume", "1\nother=3"),
        ] {
            assert!(patch(text, Values::from([(k.into(), v.into())])).is_err());
        }
    }
    #[test]
    fn legacy_and_direct_frame_edits_stay_at_30_fps() {
        let root = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-fps-test"));
        fs::create_dir_all(&root).unwrap();
        prepare_play(&root).unwrap();
        let ini = root.join("ceus.ini");
        assert!(!ini.exists());
        fs::write(
            &ini,
            "fps60=1\nframegen=1\nfps60_lock=1\nfps60=1\nframe_rate=60\nvolume=2\n",
        )
        .unwrap();
        let values = snapshot(&root).unwrap().values;
        assert_eq!(values["frame_rate"], "60");
        prepare_play(&root).unwrap();
        let text = read_ini(&root).unwrap();
        assert!(text.starts_with("frame_rate=60\nvolume=2\n"));
        assert_eq!(snapshot(&root).unwrap().values["frame_rate"], "60");
        for key in ["fps60", "fps60_lock", "framegen"] {
            assert_eq!(values[key], "0");
            assert_eq!(text.matches(&format!("{key} = 0\n")).count(), 1);
            let edits = Values::from([(key.into(), "1".into())]);
            assert_eq!(patch("", edits).unwrap(), format!("{key} = 0\n"));
        }
        for key in [
            "remaster",
            "remaster_water",
            "remaster_grass",
            "remaster_grass_ground",
        ] {
            for value in ["0", "1", "2", "true", "-1"] {
                let edits = Values::from([(key.into(), value.into())]);
                let result = patch("", edits);
                assert_eq!(result.is_ok(), matches!(value, "0" | "1"));
                if let Ok(out) = result {
                    assert_eq!(out, format!("{key} = {value}\n"));
                }
            }
        }
        for (key, good, bad) in [
            ("remaster_grass_wind", "0.3", "NaN"),
            ("remaster_grass_gust", "1750", "1725"),
            ("remaster_grass_speed", "72", "301"),
            ("remaster_grass_distance", "32", "37"),
            ("remaster_water_vibrance", "150", "102"),
            ("remaster_grass_height", "150", "105.5"),
            ("remaster_grass_colour", "late_summer", "summer"),
            ("remaster_grass_vibrance", "90", "93"),
        ] {
            assert!(patch("", Values::from([(key.into(), good.into())])).is_ok());
            assert!(patch("", Values::from([(key.into(), bad.into())])).is_err());
        }
        for rate in ["30", "60", "120", "1"] {
            let edits = Values::from([("frame_rate".into(), rate.into())]);
            let res = patch(&text, edits);
            assert_eq!(res.is_ok(), matches!(rate, "30" | "60"));
            if let Ok(out) = res {
                assert!(out.contains(&format!("frame_rate = {rate}\n")));
            }
        }
        for mode in ["auto", "off", "on", "invalid"] {
            let edits = Values::from([("gpu_prepare_shaders".into(), mode.into())]);
            assert_eq!(patch(&text, edits).is_ok(), mode != "invalid");
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn import_and_remove_keep_unrelated_files() {
        let root = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-font-test"));
        let source = root.join("source");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("NINTENDO_EXT_003.BFTTF"), [0; 16]).unwrap();
        fs::write(source.join("other.ttf"), [0; 16]).unwrap();
        manage_fonts(&root, Some(&source)).unwrap();
        assert_eq!(snapshot(&root).unwrap().fonts, ["nintendo_ext_003.bfttf"]);
        fs::write(root.join("fonts/keep.ttf"), [0; 16]).unwrap();
        manage_fonts(&root, None).unwrap();
        assert!(snapshot(&root).unwrap().fonts.is_empty());
        assert!(
            root.join("fonts/keep.ttf").is_file()
                && source.join("NINTENDO_EXT_003.BFTTF").is_file()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
