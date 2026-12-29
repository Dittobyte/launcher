// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::mods::{self, Scope};

/// A game folder with Bigger Stacks (code, one hook point) and a personal mod, and an empty world.
fn fixture(name: &str) -> (PathBuf, PathBuf) {
    let dir = mods::testkit::temp_game_dir(name);
    let add = |id: &str, scope: &str, offset: &str, settings: &str| {
        let bin = mods::mods_dir(&dir).join(id).join("bin").join(ffi::platform_tag());
        fs::create_dir_all(&bin).unwrap();
        let library = if cfg!(windows) { "mod.dll" } else if cfg!(target_os = "macos") { "mod.dylib" } else { "mod.so" };
        fs::write(bin.join(library), id).unwrap();
        fs::write(
            mods::mods_dir(&dir).join(id).join("mod.toml"),
            format!(
                "id = \"{id}\"\nversion = \"1.0.1\"\nscope = \"{scope}\"\n{settings}\n[[hooks.\"{}\"]]\nname = \"p\"\ntarget = \"main+{offset}\"\nword = 0xd503201f\nkind = \"observe\"\n",
                ffi::game_version()
            ),
        )
        .unwrap();
        mods::set_enabled(&dir, id, true, true).unwrap();
    };
    add("bigger_stacks", "all", "0x100", "[[settings]]\nkey = \"size\"\ntype = \"number\"\nlabel = \"Size\"\ndefault = 255\nmin = 10\nmax = 255\nstep = 5\n");
    add("camera", "client", "0x200", "");
    let world = dir.join("world");
    fs::create_dir_all(&world).unwrap();
    (dir, world)
}

fn row(rows: Vec<ModRow>, id: &str) -> ModRow {
    rows.into_iter().find(|r| r.id == id).unwrap()
}

/// What Set up leaves behind once both co-op programs are built with the plan's points.
fn build_points(dir: &Path) {
    mods::refresh_plan(dir).unwrap();
    fs::create_dir_all(dir.join("build")).unwrap();
    // the record as Recompia's modplan.py built_text() writes it: its own header, and the site kind as a fifth column
    let plan = fs::read_to_string(dir.join(gamebuild::MOD_PLAN)).unwrap();
    let points: String = plan.lines().filter(|l| !l.starts_with('#')).map(|l| format!("{l}\tinline\n")).collect();
    assert!(points.contains("main\t0x100\tobserve\t0xd503201f\tinline\n"), "the spelling modplan.py uses: {points}");
    let head = "# modtopia hooks 1\n# game 3.0.0\n# hash 00\n# module\toffset\tkind\tword\tsite\n";
    fs::write(dir.join(SERVER_POINTS), format!("{head}{points}")).unwrap();
}

/// The mods that load with a layer, and Bigger Stacks' size there.
fn loads(dir: &Path, key: &str) -> (Vec<String>, f64) {
    let core = mods::open_account(dir, key);
    let found = core.mods();
    let mut on: Vec<String> = found.iter().filter(|m| m.state == ffi::STATE_OK).map(|m| m.id.clone()).collect();
    on.sort();
    let at = found.iter().position(|m| m.id == "bigger_stacks").unwrap();
    (on, core.settings(at as i32)[0].number)
}

#[test]
fn a_world_keeps_its_own_list_when_solo_changes() {
    let (dir, world) = fixture("world-mods-own");
    build_points(&dir);
    assert!(row(list(&dir, &world).unwrap(), "bigger_stacks").on, "a world without a list starts with what Solo has on");
    assert!(!file_of(&world).exists(), "looking writes nothing");
    assert_eq!(for_server(&dir, &world).unwrap(), SERVER_KEY);
    assert!(file_of(&world).exists());

    mods::set_enabled(&dir, "bigger_stacks", false, false).unwrap();
    mods::set_setting(&dir, "bigger_stacks", "size", Some(100.0), None).unwrap();
    for_server(&dir, &world).unwrap();
    assert_eq!(loads(&dir, SERVER_KEY), (vec!["bigger_stacks".to_string()], 255.0), "only the world's mods, with the world's value");
    for_own_client(&dir, &world).unwrap();
    assert_eq!(loads(&dir, CLIENT_KEY), (vec!["bigger_stacks".to_string(), "camera".to_string()], 255.0), "the host's game follows the world and keeps personal mods");

    set(&dir, &world, "bigger_stacks", None, Some(("size", 9999.0))).unwrap();
    assert_eq!(row(list(&dir, &world).unwrap(), "bigger_stacks").settings[0].number, 255.0);
    set(&dir, &world, "bigger_stacks", Some(false), Some(("size", 50.0))).unwrap();
    mods::set_enabled(&dir, "bigger_stacks", true, false).unwrap();
    for_server(&dir, &world).unwrap();
    assert!(loads(&dir, SERVER_KEY).0.is_empty(), "off for the world, whatever Solo has");
    for_own_client(&dir, &world).unwrap();
    assert_eq!(loads(&dir, CLIENT_KEY).0, ["camera"]);
    assert!(mods::list_in(&dir, &Scope::Global).unwrap().mods.iter().all(|m| m.enabled), "Solo's switches are never changed");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn set_up_builds_the_points_of_shared_mods_that_are_off() {
    let (dir, world) = fixture("world-mods-plan");
    mods::set_enabled(&dir, "bigger_stacks", false, false).unwrap();
    let plan = fs::read_to_string(dir.join(gamebuild::MOD_PLAN)).unwrap();
    assert!(plan.contains("0x100") && plan.contains("0x200"), "{plan}");
    build_points(&dir);
    set(&dir, &world, "bigger_stacks", Some(true), None).unwrap();
    for_server(&dir, &world).unwrap();
    mods::refresh_plan(&dir).unwrap();
    assert_eq!(fs::read_to_string(dir.join(gamebuild::MOD_PLAN)).unwrap(), plan, "a world's switch asks for no new build");
    mods::set_enabled(&dir, "camera", false, false).unwrap();
    assert!(!fs::read_to_string(dir.join(gamebuild::MOD_PLAN)).unwrap().contains("0x200"), "a personal mod that is off is not built in");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_mod_that_cannot_run_stops_the_start_and_says_why() {
    let (dir, world) = fixture("world-mods-refuse");
    let e = for_server(&dir, &world).unwrap_err();
    assert!(e.contains("not built into the co-op server"), "{e}");
    build_points(&dir);
    for_server(&dir, &world).unwrap();

    let library = mods::mods_dir(&dir).join("bigger_stacks/bin").join(ffi::platform_tag()).join(if cfg!(windows) { "mod.dll" } else if cfg!(target_os = "macos") { "mod.dylib" } else { "mod.so" });
    fs::write(library, "changed").unwrap();
    assert_eq!(row(list(&dir, &world).unwrap(), "bigger_stacks").problem, "not_allowed");
    assert!(for_server(&dir, &world).unwrap_err().contains("new code"));

    fs::remove_dir_all(mods::mods_dir(&dir).join("bigger_stacks")).unwrap();
    assert!(for_server(&dir, &world).unwrap_err().contains("not installed"));
    assert!(set(&dir, &world, "bigger_stacks", Some(true), None).is_err());
    set(&dir, &world, "bigger_stacks", Some(false), None).unwrap();
    for_server(&dir, &world).unwrap();

    fs::write(file_of(&world), "{ broken").unwrap();
    assert!(list(&dir, &world).is_err() && for_server(&dir, &world).is_err(), "a damaged list is never taken for an empty one");
    let _ = fs::remove_dir_all(dir);
}
