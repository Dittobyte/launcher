// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod diagnostics;

mod backup_cmds;
mod branding;
mod branding_cmds;
mod child_lines;
mod cloud_account;
mod cloud_passkey;
mod cloud_signin;
mod cli;
mod cli_progress;
mod components;
mod components_cmds;
mod config;
mod ceus_saves;
mod ceus_mods;
mod ceus_mods_install;
mod ceus_mods_toml;
mod ceus_settings;
mod ceus_about;
mod ceus_cmds;
mod ceus_component;
mod crest;
mod crest_cmds;
mod crest_host;
mod dialogs;
mod dlss;
mod dlss_cmds;
mod download;
mod dump;
mod dump_cmds;
mod editor_app;
mod editor_cmds;
mod error;
mod events;
mod exe_icon;
mod achievements;
mod achievements_cmds;
mod fsutil;
mod game_process;
mod game_stderr;
mod local_files;
mod gamebuild;
mod gh_product;
mod gh_product_job;
mod griddb;
mod griddb_api;
mod griddb_cmds;
mod guard;
mod harness;
mod home_count;
mod host;
mod ini;
mod keep_awake;
mod lan;
mod logbundle;
mod logbundle_cmds;
mod logbundle_people;
mod machine_id;
mod managed;
#[cfg(test)]
mod migration_tests;
mod masked;
mod modtopia_component;
mod modtopia_ffi;
mod mods;
mod mods_carried;
mod mods_catalog;
mod mods_cmds;
mod mods_hidden;
mod mods_install;
mod mods_lock;
mod mods_scope;
mod mods_update;
mod nsp;
mod notify;
mod launch;
mod launcher_log;
mod launcher_update;
mod nup;
mod nx;
mod online;
mod pad;
mod page_fresh;
mod open;
mod paths;
mod pictures;
mod pictures_cmds;
mod play;
mod play_run;
mod play_time;
mod player_settings;
mod player_session;
mod presence;
mod proc_tree;
mod preflight;
mod prompts;
mod profile_cmds;
mod profile_store;
mod profiles;
mod public_ip;
mod ratings;
mod ratings_cmds;
mod ratings_token;
mod readiness;
mod recompia_version;
mod experiment_install;
mod experiments;
use pokopia_relay as relay;
mod relay_cmds;
mod release_names;
mod remote_notices;
mod releases;
mod rename_migrate;
mod repair;
mod repair_cmds;
mod report;
mod report_cmds;
mod report_config;
mod report_game;
mod report_outbox;
mod report_picture;
mod rollback;
mod runtime_api;
mod savebackup;
mod saveimport;
mod saves;
mod settings;
mod settings_cmds;
mod schedule;
mod setup_job;
mod setup_run;
mod setuplog;
mod shader_archive;
mod shaders;
mod single_instance;
mod steam;
mod steam_account;
mod steam_cmds;
mod steam_dirs;
mod steam_entry;
mod steam_profiles;
mod steam_vdf;
mod states;
mod storage;
#[cfg(debug_assertions)]
mod testhook;
mod themes;
mod themes_bundled;
mod themes_cmds;
mod unpack;
mod update;
mod update_apply;
mod update_check;
mod update_schedule;
mod update_game;
mod update_run;
mod update_cmds;
#[cfg(target_os = "linux")]
mod web_renderer;
#[cfg(windows)]
mod webview2;
#[cfg(any(windows, test))]
mod webview2_pin;
#[cfg(any(windows, test))]
mod webview2_texts;
mod window;
mod world_album;
mod world_mods;
mod world_server;
mod world_server_cmds;
mod world_source;
mod world_version;
mod writecheck;
mod zipin;
mod zipout;
mod zonith;
mod zonith_cmds;

use std::sync::atomic::Ordering;

use config::{load_config, game_dir};
use paths::{exe_dir, launcher_path};
use states::States;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == preflight::PROBE_ARG) {
        std::process::exit(preflight::run_probe_child());
    }
    preflight::enable_child_probe();
    if let Some(code) = cli::dispatch(&args) {
        std::process::exit(code);
    }
    launcher_log::start();
    readiness::PLAY_AFTER_UPDATE.store(args.iter().any(|a| a == "--play-after"), Ordering::SeqCst);
    let updated_flag = args.iter().any(|a| a == "--updated");
    readiness::UPDATED.store(updated_flag, Ordering::SeqCst);
    readiness::LAUNCHER_UPDATED.store(args.iter().any(|a| a == update::LAUNCHER_UPDATED_ARG), Ordering::SeqCst);
    // Single GUI instance (CLI modes like --play, --set-up and --host were dispatched above and run freely beside an open window).
    let primary_guard = single_instance::acquire(env!("CARGO_PKG_VERSION"), updated_flag);
    #[cfg(windows)]
    {
        if args.iter().any(|a| a == webview2::ARG) {
            webview2::recover(primary_guard);
        }
        webview2::choose();
    }
    single_instance::record_startup_binary(env!("CARGO_PKG_VERSION"));
    // --profile (Steam's per-profile shortcuts) is selected before the page loads; a refusal is shown on the page
    if let Err(why) = cli::select_window_profile(&args) {
        diagnostic!("--profile: {why}");
        readiness::refuse_start_profile(why);
    }
    #[cfg(target_os = "linux")]
    web_renderer::set_up();
    states::install(tauri::Builder::default().plugin(tauri_plugin_dialog::init()))
        // a swap cut off by closing the window would have to wait for the next start to be undone
        .on_window_event(window::on_event)
        // the themes (themes.rs): their pictures, read only, from the player's themes folder or the community packs' folder
        .register_uri_scheme_protocol(themes::PROTOCOL, |_, request| themes::respond(&request))
        .register_uri_scheme_protocol(griddb::PROTOCOL, |_, request| griddb::respond(&request))
        // the save editor's own pages, read only, from the unpacked editor that is open
        .register_uri_scheme_protocol(editor_app::PROTOCOL, |_, request| editor_app::respond(&request))
        .register_uri_scheme_protocol(pictures::PROTOCOL, |_, request| pictures::respond(&request))
        .setup(move |app| {
            themes::init_default();
            let window = page_fresh::create_main_window(app);
            #[cfg(windows)]
            let window = match window {
                Ok(window) => {
                    webview2::works();
                    window
                }
                Err(e) => {
                    drop(primary_guard); // the start that follows needs the lock
                    webview2::window_failed(&e.to_string())
                }
            };
            #[cfg(not(windows))]
            let window = window?;
            window::init(app.handle());
            // a failed screen query only means the window keeps its default size: it must never stop the launcher from starting
            let _ = window::fit_window(&window, load_config(app.handle()).window);
            if let Some(guard) = primary_guard {
                single_instance::attach_app(app.handle().clone(), guard);
            }
            branding::apply_window(app.handle(), &branding::Branding::of(&load_config(app.handle())));
            // Link Play starts from its defaults on every launcher start: nothing left from an earlier session decides the next one (#239)
            if let Err(e) = settings::reset_link_play(&game_dir(app.handle())) {
                diagnostic!("Link Play reset: {e}");
            }
            // what the last update left: its folder, the old launcher (still exiting after a restart), a cut-off swap; then the first
            // start under the launcher's new file name
            if let Some(launcher) = launcher_path() {
                let handle = app.handle().clone();
                let st = app.updates().inner().clone();
                st.set_cleaning(true);
                std::thread::spawn(move || {
                    let (root, game) = (exe_dir(), game_dir(&handle));
                    update::clean_start(&root, &update::old_files(&launcher, &game));
                    rename_migrate::on_start(&handle, &launcher);
                    editor_app::remove_previous_editor(&root, &game);
                    st.set_cleaning(false);
                    branding::on_start(&load_config(&handle));
                });
            }
            // controllers read natively, for a webview without the Gamepad API (pad.rs)
            pad::start(app.handle().clone());
            // Mod loaders for every game (Modtopia, Ceus Mod Loader, ...): activate cached copies, then check for updates.
            let initial_game = game_dir(app.handle());
            components::init_all(&initial_game);
            components::check_all_async(app.handle().clone());
            // "Report a bug" in the game, and reports an earlier start could not send
            let handle = app.handle().clone();
            report_game::start(move || game_dir(&handle));
            // The launcher's own update check (every 5 minutes) and the games' (every 30), from now on
            update_schedule::start(app.handle().clone());
            #[cfg(debug_assertions)]
            testhook::drive_page(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            experiments::experiment_catalog,
            experiments::switch_experiment,
            config::world_player_limit,
            notify::set_notify_texts,
            report_cmds::report_ready,
            report_cmds::send_report,
            report_cmds::set_report_texts,
            #[cfg(debug_assertions)]
            testhook::test_report,
            config::get_config,
            readiness::launcher_state,
            update_cmds::get_releases,
            update_cmds::install_update,
            update_cmds::set_update_play_after,
            update_cmds::list_builds,
            update_cmds::install_version,
            update_cmds::cancel_update,
            update_schedule::update_check_status,
            update_schedule::check_updates,
            update_schedule::launcher_check_status,
            update_schedule::check_launcher_update,
            launcher_update::install_launcher_update,
            page_fresh::reload_fresh_page,
            page_fresh::take_preserved_storage,
            single_instance::restart_launcher,
            open::open_link,
            cloud_signin::cloud_signin_state,
            cloud_signin::cloud_signin_begin,
            cloud_signin::cloud_signin_cancel,
            cloud_signin::cloud_sign_out,
            cloud_signin::cloud_account_page,
            cloud_passkey::cloud_passkey_begin,
            open::open_licenses_dir,
            config::save_config,
            readiness::get_overview,
            dialogs::pick_folder,
            dump_cmds::validate_dump,
            dialogs::pick_package,
            dialogs::pick_nsp,
            dump_cmds::import_dlc,
            dump_cmds::import_package,
            dump_cmds::best_package,
            dump_cmds::cancel_unpack,
            dump_cmds::save_dump,
            dump_cmds::saved_game_build,
            settings_cmds::read_settings,
            settings_cmds::write_settings,
            settings_cmds::prompt_icon_pack,
            launch::play,
            setup_job::setup_status,
            setup_job::start_setup,
            setup_job::coop_setup,
            setup_job::preflight,
            setup_job::open_setup_log,
            setup_job::cancel_setup,
            storage::shader_storage,
            storage::compact_shaders,
            storage::expand_shaders,
            storage::cancel_shader_storage,
            dlss_cmds::dlss_status,
            dlss_cmds::fetch_dlss,
            launch::game_status,
            saves::save_sources,
            saves::import_save,
            saves::open_save_dir,
            saves::check_save_dir,
            profile_cmds::profiles_list,
            profile_cmds::profiles_play_time,
            profile_cmds::profile_add,
            profile_cmds::profile_rename,
            profile_cmds::profile_remove,
            profile_cmds::profile_select,
            repair_cmds::repair_plan,
            repair_cmds::repair_apply,
            repair_cmds::repair_undo,
            repair_cmds::repair_last,
            backup_cmds::backup_status,
            backup_cmds::backup_list,
            backup_cmds::backup_now,
            backup_cmds::backup_restore,
            backup_cmds::open_backup_dir,
            editor_cmds::editor_open,
            editor_cmds::editor_input,
            editor_cmds::editor_close,
            branding_cmds::apply_branding,
            themes_cmds::list_themes,
            griddb_cmds::griddb_hero,
            griddb_cmds::griddb_thumb,
            griddb_cmds::griddb_heroes,
            griddb_cmds::griddb_asset,
            griddb_cmds::griddb_assets,
            griddb_cmds::griddb_search,
            griddb_cmds::griddb_has_key,
            griddb_cmds::griddb_set_key,
            pictures_cmds::pictures_list,
            pictures_cmds::pictures_pick_file,
            pictures_cmds::pictures_set_file,
            pictures_cmds::pictures_set_griddb,
            pictures_cmds::pictures_set_layout,
            pictures_cmds::pictures_reset,
            themes_cmds::add_theme,
            themes_cmds::remove_theme_pack,
            themes_cmds::set_theme,
            themes_cmds::open_themes_dir,
            dialogs::pick_theme_file,
            steam_cmds::steam_status,
            steam_cmds::steam_add,
            steam_cmds::steam_remove,
            open::open_game_file,
            logbundle_cmds::save_log_bundle,
            open::open_game_dir,
            relay_cmds::relay_start,
            relay_cmds::relay_stop,
            relay_cmds::relay_status,
            relay_cmds::lan_report,
            relay_cmds::public_ip,

            mods_cmds::mods_list,
            mods_cmds::mods_set_enabled,
            mods_cmds::mods_move,
            mods_cmds::mods_set_setting,
            mods_cmds::mods_remove,
            mods_cmds::mods_catalog,
            remote_notices::remote_notices,
            remote_notices::closed_notices,
            remote_notices::close_notices,
            ratings_cmds::mods_ratings,
            ratings_cmds::mods_rate,
            mods_cmds::mods_install,
            mods_cmds::mods_auto_update,
            mods_cmds::mods_keep_locked,
            mods_cmds::mods_set_lock,
            mods_cmds::open_mods_dir,
            components_cmds::components_status,
            components_cmds::component_check,
            components_cmds::component_update,
            achievements_cmds::achievements_view,
            zonith_cmds::zonith_status,
            zonith_cmds::zonith_download,
            zonith_cmds::zonith_cancel,
            zonith_cmds::zonith_setup,
            zonith_cmds::zonith_play,
            zonith_cmds::zonith_open_dir,
            ceus_saves::ceus_saves,
            ceus_mods::ceus_mods,
            ceus_settings::ceus_settings,
            ceus_settings::ceus_write_settings,
            ceus_settings::ceus_fonts,
            ceus_about::ceus_setup_log,
            ceus_about::ceus_open_folder,
            ceus_about::ceus_export_logs,
            ceus_about::ceus_remove_game_files,
            ceus_cmds::ceus_status,
            ceus_cmds::ceus_download,
            ceus_cmds::ceus_cancel,
            ceus_cmds::ceus_set_dump,
            ceus_cmds::ceus_prepare,
            ceus_cmds::ceus_play,
            ceus_cmds::ceus_open_dir,
            crest_cmds::crest_status,
            crest_cmds::crest_download,
            crest_cmds::crest_cancel,
            crest_cmds::crest_set_dump,
            crest_cmds::crest_prepare,
            crest_cmds::crest_play,
            crest_cmds::crest_open_dir,
            crest_cmds::crest_settings,
            crest_cmds::crest_write_settings,
            pad::pad_poll,
            world_server_cmds::world_server_status,
            world_server_cmds::world_server_worlds,
            world_server_cmds::world_server_folder,
            world_server_cmds::world_server_create_from_save,
            world_server_cmds::world_server_v2_saves,
            world_server_cmds::world_server_game,
            world_server_cmds::world_server_copy_for_newer_game,
            world_server_cmds::world_server_has_starter,
            world_server_cmds::world_server_create_new,
            world_server_cmds::world_server_init_world,
            world_server_cmds::world_server_start,
            world_server_cmds::world_server_stop,
            world_server_cmds::world_server_send,
            world_server_cmds::world_server_join,
            world_server_cmds::world_server_open_dir,
            world_server_cmds::world_server_backups,
            world_server_cmds::world_server_backup_now,
            world_server_cmds::world_server_restore_backup,
            world_server_cmds::world_server_mods,
            world_server_cmds::world_server_set_mod,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}
