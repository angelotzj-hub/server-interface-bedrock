use crate::database::{add_backup, get_all_backups, update_backup_status};
use crate::models::BackupInfo;
use crate::utils::{calculate_dir_size, copy_dir_all, format_bytes, get_backups_dir};
use anyhow::{Context, Result};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

#[tauri::command]
pub async fn list_backups(app_handle: AppHandle) -> Result<Vec<BackupInfo>, String> {
    crate::database::get_all_backups(&app_handle).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_backup(
    app_handle: AppHandle,
    name: String,
    backup_type: String,
    source_path: String,
) -> Result<BackupInfo, String> {
    let source = PathBuf::from(&source_path);

    if !source.exists() {
        return Err("Source path does not exist".to_string());
    }

    let backup_dir = get_backups_dir().join(&backup_type);
    std::fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;

    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let backup_name = format!("{}_{}", name, timestamp);
    let backup_path = backup_dir.join(&backup_name);

    let backup = BackupInfo {
        id: Uuid::new_v4().to_string(),
        name: backup_name.clone(),
        backup_type: backup_type.clone(),
        source_path: source_path.clone(),
        backup_path: backup_path.to_string_lossy().to_string(),
        size_bytes: 0,
        status: "in_progress".to_string(),
        metadata: serde_json::json!({"source": source_path}),
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    add_backup(&app_handle, &backup).map_err(|e| e.to_string())?;

    // Perform backup in background
    let app_handle_clone = app_handle.clone();
    let backup_id = backup.id.clone();
    let source_clone = source.clone();
    let backup_path_clone = backup_path.clone();

    tokio::spawn(async move {
        match copy_dir_all(&source_clone, &backup_path_clone) {
            Ok(_) => {
                let size = calculate_dir_size(&backup_path_clone).unwrap_or(0);
                let _ = update_backup_status(&app_handle_clone, &backup_id, "completed");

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
}

#[tauri::command]
pub async fn restore_backup(
    app_handle: AppHandle,
    backup_id: String,
    target_path: Option<String>,
) -> Result<bool, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups.iter().find(|b| b.id == backup_id);

    if let Some(backup) = backup {
        let backup_path = PathBuf::from(&backup.backup_path);
        let restore_path = target_path
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(&backup.source_path));

        if !backup_path.exists() {
            return Err("Backup directory does not exist".to_string());
        }

        // Create a backup of current state before restoring
        if restore_path.exists() {
            let pre_restore_dir = get_backups_dir().join("pre_restore");
            std::fs::create_dir_all(&pre_restore_dir).map_err(|e| e.to_string())?;

            let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
            let pre_restore_path =
                pre_restore_dir.join(format!("pre_restore_{}_{}", backup.name, timestamp));

            copy_dir_all(&restore_path, &pre_restore_path).map_err(|e| e.to_string())?;
        }

        // Remove current
        if restore_path.exists() {
            std::fs::remove_dir_all(&restore_path).map_err(|e| e.to_string())?;
        }

        // Restore from backup
        copy_dir_all(&backup_path, &restore_path).map_err(|e| e.to_string())?;

        let _ = app_handle.emit("backup-restored", backup_id);

        Ok(true)
    } else {
        Err("Backup not found".to_string())
    }
}

#[tauri::command]
pub async fn delete_backup(app_handle: AppHandle, backup_id: String) -> Result<bool, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups.iter().find(|b| b.id == backup_id);

    if let Some(backup) = backup {
        let backup_path = PathBuf::from(&backup.backup_path);

        if backup_path.exists() {
            std::fs::remove_dir_all(&backup_path).map_err(|e| e.to_string())?;
        }

        crate::database::delete_backup(&app_handle, &backup_id).map_err(|e| e.to_string())?;

        let _ = app_handle.emit("backup-deleted", backup_id);

        Ok(true)
    } else {
        Err("Backup not found".to_string())
    }
}

#[tauri::command]
pub async fn get_backup_details(
    app_handle: AppHandle,
    backup_id: String,
) -> Result<Option<BackupInfo>, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    Ok(backups.into_iter().find(|b| b.id == backup_id))
}

#[tauri::command]
pub async fn verify_backup(
    app_handle: AppHandle,
    backup_id: String,
) -> Result<BackupVerificationResult, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups.iter().find(|b| b.id == backup_id);

    if let Some(backup) = backup {
        let backup_path = PathBuf::from(&backup.backup_path);

        if !backup_path.exists() {
            return Ok(BackupVerificationResult {
                exists: false,
                size_bytes: 0,
                file_count: 0,
                is_complete: false,
                errors: vec!["Backup directory does not exist".to_string()],
            });
        }

        let mut file_count = 0;
        let mut total_size = 0u64;
        let mut errors = Vec::new();

        for entry in walkdir::WalkDir::new(&backup_path) {
            match entry {
                Ok(entry) => {
                    if entry.file_type().is_file() {
                        file_count += 1;
                        if let Ok(metadata) = entry.metadata() {
                            total_size += metadata.len();
                        }
                    }
                }
                Err(e) => {
                    errors.push(format!("Walk error: {}", e));
                }
            }
        }

        let is_complete = backup.status == "completed" && errors.is_empty();

        Ok(BackupVerificationResult {
            exists: true,
            size_bytes: total_size,
            file_count,
            is_complete,
            errors,
        })
    } else {
        Err("Backup not found".to_string())
    }
}

#[derive(serde::Serialize)]
pub struct BackupVerificationResult {
    pub exists: bool,
    pub size_bytes: u64,
    pub file_count: usize,
    pub is_complete: bool,
    pub errors: Vec<String>,
}

#[tauri::command]
pub async fn create_full_backup(app_handle: AppHandle) -> Result<BackupInfo, String> {
    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if config.server_path.is_empty() {
        return Err("Server path not configured".to_string());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let backup_name = format!("full_backup_{}", timestamp);

    create_backup(
        app_handle,
        backup_name,
        "full".to_string(),
        server_dir.to_string_lossy().to_string(),
    )
    .await
}
