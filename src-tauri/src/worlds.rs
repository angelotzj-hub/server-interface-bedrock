use crate::database::{
    add_backup, add_world, delete_backup, get_all_backups, get_all_worlds, update_backup_status,
    update_world,
};
use crate::models::{BackupInfo, WorldInfo};
use crate::utils::{calculate_dir_size, copy_dir_all, format_bytes, get_backups_dir};
use anyhow::{Context, Result};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

#[tauri::command]
pub async fn list_worlds(app_handle: AppHandle) -> Result<Vec<WorldInfo>, String> {
    crate::database::get_all_worlds(&app_handle).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_active_world(app_handle: AppHandle) -> Result<Option<WorldInfo>, String> {
    let worlds = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    Ok(worlds.into_iter().find(|w| w.is_active))
}

#[tauri::command]
pub async fn create_world_backup(
    app_handle: AppHandle,
    world_id: String,
) -> Result<BackupInfo, String> {
    let worlds = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    let world = worlds.iter().find(|w| w.id == world_id);

    if let Some(world) = world {
        let world_path = PathBuf::from(&world.path);

        if !world_path.exists() {
            return Err("World directory does not exist".to_string());
        }

        let backup_dir = get_backups_dir().join("worlds");
        std::fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;

        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let backup_name = format!("{}_{}", world.name, timestamp);
        let backup_path = backup_dir.join(&backup_name);

        // Create backup record
        let backup = BackupInfo {
            id: Uuid::new_v4().to_string(),
            name: backup_name.clone(),
            backup_type: "world".to_string(),
            source_path: world.path.clone(),
            backup_path: backup_path.to_string_lossy().to_string(),
            size_bytes: 0,
            status: "in_progress".to_string(),
            metadata: serde_json::json!({"world_id": world.id, "world_name": world.name}),
            created_at: chrono::Utc::now().to_rfc3339(),
        };

        add_backup(&app_handle, &backup).map_err(|e| e.to_string())?;

        // Perform backup in background
        let app_handle_clone = app_handle.clone();
        let backup_id = backup.id.clone();
        let world_path_clone = world_path.clone();
        let backup_path_clone = backup_path.clone();

        tokio::spawn(async move {
            match copy_dir_all(&world_path_clone, &backup_path_clone) {
                Ok(_) => {
                    let size = calculate_dir_size(&backup_path_clone).unwrap_or(0);
                    let _ = update_backup_status(&app_handle_clone, &backup_id, "completed");

                    // Update backup with size
                    if let Ok(conn) = crate::database::get_db_connection(&app_handle_clone) {
                        let _ = conn.execute(
                            "UPDATE backups SET size_bytes = ?1 WHERE id = ?2",
                            rusqlite::params![size, backup_id],
                        );
                    }

                    let _ = app_handle_clone.emit("backup-completed", backup_id);
                }
                Err(e) => {
                    let _ = update_backup_status(&app_handle_clone, &backup_id, "failed");
                    let _ = app_handle_clone.emit("backup-failed", format!("{}: {}", backup_id, e));
                }
            }
        });

        Ok(backup)
    } else {
        Err("World not found".to_string())
    }
}

#[tauri::command]
pub async fn restore_world_backup(
    app_handle: AppHandle,
    backup_id: String,
) -> Result<bool, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups.iter().find(|b| b.id == backup_id);

    if let Some(backup) = backup {
        if backup.backup_type != "world" {
            return Err("Backup is not a world backup".to_string());
        }

        let backup_path = PathBuf::from(&backup.backup_path);
        let source_path = PathBuf::from(&backup.source_path);

        if !backup_path.exists() {
            return Err("Backup directory does not exist".to_string());
        }

        // Create a backup of current world before restoring
        if source_path.exists() {
            let current_backup_dir = get_backups_dir().join("pre_restore");
            std::fs::create_dir_all(&current_backup_dir).map_err(|e| e.to_string())?;

            let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
            let current_backup_path = current_backup_dir.join(format!("pre_restore_{}", timestamp));

            copy_dir_all(&source_path, &current_backup_path).map_err(|e| e.to_string())?;
        }

        // Remove current world
        if source_path.exists() {
            std::fs::remove_dir_all(&source_path).map_err(|e| e.to_string())?;
        }

        // Restore from backup
        copy_dir_all(&backup_path, &source_path).map_err(|e| e.to_string())?;

        let _ = app_handle.emit("world-restored", backup_id);

        Ok(true)
    } else {
        Err("Backup not found".to_string())
    }
}

#[tauri::command]
pub async fn delete_world_backup(app_handle: AppHandle, backup_id: String) -> Result<bool, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups.iter().find(|b| b.id == backup_id);

    if let Some(backup) = backup {
        let backup_path = PathBuf::from(&backup.backup_path);

        if backup_path.exists() {
            std::fs::remove_dir_all(&backup_path).map_err(|e| e.to_string())?;
        }

        delete_backup(&app_handle, &backup_id).map_err(|e| e.to_string())?;

        let _ = app_handle.emit("backup-deleted", backup_id);

        Ok(true)
    } else {
        Err("Backup not found".to_string())
    }
}

#[tauri::command]
pub async fn get_world_details(
    app_handle: AppHandle,
    world_id: String,
) -> Result<Option<WorldInfo>, String> {
    let worlds = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    Ok(worlds.into_iter().find(|w| w.id == world_id))
}

#[tauri::command]
pub async fn open_world_folder(app_handle: AppHandle, world_id: String) -> Result<bool, String> {
    let worlds = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    let world = worlds.iter().find(|w| w.id == world_id);

    if let Some(world) = world {
        let path = PathBuf::from(&world.path);

        if path.exists() {
            #[cfg(windows)]
            {
                std::process::Command::new("explorer")
                    .arg(&path)
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(not(windows))]
            {
                std::process::Command::new("xdg-open")
                    .arg(&path)
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok(true)
        } else {
            Err("World folder does not exist".to_string())
        }
    } else {
        Err("World not found".to_string())
    }
}

#[tauri::command]
pub async fn scan_worlds(app_handle: AppHandle) -> Result<Vec<WorldInfo>, String> {
    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if config.server_path.is_empty() {
        return Ok(Vec::new());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let worlds_dir = server_dir.join("worlds");

    if !worlds_dir.exists() {
        return Ok(Vec::new());
    }

    let mut found_worlds = Vec::new();

    for entry in std::fs::read_dir(&worlds_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();

        if path.is_dir() {
            // Try to read level.dat or world info
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Unknown")
                .to_string();

            let size = calculate_dir_size(&path).unwrap_or(0);

            // Check if this is the active world from server.properties
            let is_active = if let Ok(props) = crate::server::read_server_properties(&server_dir) {
                props.get("level-name").map(|n| n == &name).unwrap_or(false)
            } else {
                false
            };

            let world = WorldInfo {
                id: Uuid::new_v4().to_string(),
                name,
                path: path.to_string_lossy().to_string(),
                is_active,
                game_mode: None,
                difficulty: None,
                level_type: None,
                seed: None,
                version: None,
                size_bytes: size,
                created_at: chrono::Utc::now().to_rfc3339(),
                updated_at: chrono::Utc::now().to_rfc3339(),
            };

            found_worlds.push(world);
        }
    }

    // Save to database
    for world in &found_worlds {
        let _ = add_world(&app_handle, world);
    }

    Ok(found_worlds)
}
