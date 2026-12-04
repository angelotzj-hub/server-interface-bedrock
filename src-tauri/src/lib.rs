// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod addons;
mod automation;
mod backup_archive;
mod backups;
mod commands;
mod config;
mod console;
mod curseforge;
mod database;
mod diagnostics;
mod models;
mod performance;
mod permissions;
mod playit;
mod server;
mod utils;
mod worlds;

use commands::*;
use database::*;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(server::ServerProcessState::default())
        .manage(playit::PlayitProcessState::default())
        .manage(performance::PerformanceMonitorState::default())
        .setup(|app| {
            // Initialize database
            if let Err(e) = init_database(app.handle()) {
                eprintln!("Failed to initialize database: {}", e);
            }

            // Ensure directories exist
            if let Err(e) = crate::utils::ensure_dirs() {
                eprintln!("Failed to create directories: {}", e);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // System commands
            greet,
            get_app_version,
            get_system_info,
            // Server commands
            server::get_server_status,
            performance::get_performance_settings,
            performance::save_performance_settings,
            performance::get_server_process_metrics,
            performance::preview_property_preset,
            performance::apply_property_preset,
            performance::get_properties_history,
            performance::compare_properties_version,
            performance::revert_properties_version,
            diagnostics::validate_server_setup,
            diagnostics::get_doctor_report,
            activity::get_activity_log,
            activity::get_server_statistics,
            activity::get_recent_crash_reports,
            permissions::get_player_permissions,
            permissions::save_player_permissions,
            server::start_server,
            server::stop_server,
            server::restart_server,
            server::detect_server_installation,
            server::validate_server_path,
            // Addon commands
            addons::list_addons,
            addons::install_addon,
            addons::uninstall_addon,
            addons::activate_addon,
            addons::deactivate_addon,
            addons::analyze_addon,
            addons::import_addon_files,
            addons::get_addon_details,
            addons::check_dependencies,
            addons::scan_addons_directory,
            addons::list_installed_addons,
            addons::set_addon_classification_cmd,
            addons::get_active_packs_cmd,
            addons::move_active_pack_cmd,
            addons::set_addon_active_cmd,
            addons::list_addon_trash_cmd,
            addons::restore_addon_trash_cmd,
            addons::create_pack_test_environment,
            addons::cleanup_pack_test_environment,
            addons::get_pack_test_status,
            addons::run_addon_migration,
            addons::preview_addon_migration,
            // Playit commands
            playit::get_playit_status,
            playit::start_playit,
            playit::stop_playit,
            playit::detect_playit,
            playit::get_tunnel_info,
            // World commands
            worlds::list_worlds,
            worlds::get_active_world,
            worlds::create_world_backup,
            worlds::create_hold_backup,
            worlds::restore_world_backup,
            worlds::delete_world_backup,
            worlds::get_world_details,
            worlds::open_world_folder,
            worlds::scan_worlds,
            worlds::set_world_active,
            worlds::inspect_mcworld,
            worlds::import_mcworld,
            // Backup commands
            backups::list_backups,
            backups::create_backup,
            backups::restore_backup,
            backups::delete_backup,
            backups::get_backup_details,
            backups::verify_backup,
            backups::create_full_backup,
            backups::get_backup_policy,
            backups::set_backup_policy,
            backups::get_backup_rotation_plan,
            backups::apply_backup_rotation,
            automation::get_automation_webhook_status,
            automation::save_automation_webhook,
            automation::test_automation_webhook,
            automation::list_automation_tasks,
            automation::save_automation_task,
            automation::set_automation_task_enabled,
            automation::delete_automation_task,
            automation::list_automation_executions,
            automation::run_due_automation_tasks,
            automation::start_automation_scheduler,
            // Console commands
            console::get_console_logs,
            console::send_command,
            console::clear_console,
            console::search_console_logs,
            console::get_console_stats,
            // Player commands
            server::kick_player,
            server::op_player,
            server::deop_player,
            server::allowlist_add,
            server::allowlist_remove,
            server::allowlist_list,
            server::allowlist_reload,
            server::blocklist_add,
            server::blocklist_remove,
            server::blocklist_list,
            server::get_connected_players,
            // CurseForge commands
            curseforge::curseforge_get_categories,
            curseforge::curseforge_search_mods,
            curseforge::curseforge_get_mod,
            curseforge::curseforge_download_mod,
            // Config commands
            get_config,
            set_config,
            select_server_directory,
            select_file,
            select_addon_files,
            select_directory,
            select_server_executable,
            select_server_properties,
            select_playit_executable,
            select_backup_file,
            select_mcworld_file,
            select_world_directory,
            update_server_config_cmd,
            update_playit_config_cmd,
            get_addons_directory,
            get_migration_backup_dir,
            get_desktop_path,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                cleanup_child_processes(app_handle);
            }
        });
}

/// Kill only the children this app started, so closing the app never leaves
/// an orphan server or Playit process behind.
fn cleanup_child_processes(app_handle: &tauri::AppHandle) {
    let mut pids: Vec<u32> = Vec::new();

    if let Some(state) = app_handle.try_state::<server::ServerProcessState>() {
        if let Some(pid) = *state.pid.lock().unwrap() {
            pids.push(pid);
        }
    }
    if let Some(state) = app_handle.try_state::<playit::PlayitProcessState>() {
        if let Some(pid) = *state.pid.lock().unwrap() {
            pids.push(pid);
        }
    }

    if pids.is_empty() {
        return;
    }

    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    for pid in pids {
        if let Some(process) = sys.process(sysinfo::Pid::from_u32(pid)) {
            let _ = process.kill();
        }
    }
}

// Basic commands
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! Welcome to SERVER BEDROCK INTERFACE!", name)
}

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
fn get_system_info() -> SystemInfo {
    SystemInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        local_app_data: std::env::var("LOCALAPPDATA").unwrap_or_default(),
        app_data: std::env::var("APPDATA").unwrap_or_default(),
    }
}

#[derive(serde::Serialize)]
struct SystemInfo {
    os: String,
    arch: String,
    local_app_data: String,
    app_data: String,
}
