use crate::database::{add_backup, get_all_backups, update_backup_status};
use crate::models::{BackupInfo, WorldOperationResult};
use crate::server::ServerProcessState;
use crate::utils::{calculate_dir_size, copy_dir_all, get_backups_dir};
use crate::worlds::{server_is_running, validate_world_dir};
use anyhow::Result;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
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
    state: State<'_, ServerProcessState>,
    backup_id: String,
    target_path: Option<String>,
) -> Result<WorldOperationResult, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups
        .iter()
        .find(|b| b.id == backup_id)
        .ok_or_else(|| "Copia de seguridad no encontrada".to_string())?;

    let backup_path = PathBuf::from(&backup.backup_path);
    if !backup_path.exists() {
        return Err("La carpeta de la copia de seguridad no existe".to_string());
    }

    if backup.backup_type == "world" {
        validate_world_dir(&backup_path)
            .map_err(|e| format!("La copia no es un mundo válido: {}", e))?;
    }

    let restore_path = target_path
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&backup.source_path));
    if restore_path.as_os_str().is_empty() {
        return Err("No se pudo determinar la ruta de destino".to_string());
    }

    // Stop the server if it is running: files must not change under it.
    let was_running = server_is_running(state.inner());
    if was_running {
        let _ = crate::server::stop_server(app_handle.clone(), state.clone()).await;
        let mut waited = 0;
        while server_is_running(state.inner()) && waited < 20 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            waited += 1;
        }
        if server_is_running(state.inner()) {
            return Err("No se pudo detener el servidor para restaurar la copia".to_string());
        }
    }

    // Never overwrite without a safety copy of the current state.
    let pre_restore = if restore_path.exists() {
        let pre_restore_dir = get_backups_dir().join("pre_restore");
        std::fs::create_dir_all(&pre_restore_dir).map_err(|e| e.to_string())?;
        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let pre_restore_path = pre_restore_dir.join(format!(
            "pre_restore_{}_{}",
            sanitize_file_name(&backup.name),
            timestamp
        ));
        copy_dir_all(&restore_path, &pre_restore_path).map_err(|e| e.to_string())?;
        Some(pre_restore_path)
    } else {
        None
    };

    let restore_result = (|| -> Result<()> {
        if restore_path.exists() {
            std::fs::remove_dir_all(&restore_path)?;
        }
        copy_dir_all(&backup_path, &restore_path)?;
        if backup.backup_type == "world" {
            validate_world_dir(&restore_path)?;
        }
        Ok(())
    })();

    if let Err(e) = restore_result {
        if let Some(pre) = &pre_restore {
            let _ = std::fs::remove_dir_all(&restore_path);
            let _ = copy_dir_all(pre, &restore_path);
        }
        return Err(format!("No se pudo restaurar la copia: {}", e));
    }

    let world_name = restore_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&backup.name)
        .to_string();

    if backup.backup_type == "world" {
        let _ = crate::worlds::scan_worlds(app_handle.clone()).await;
    }

    let _ = app_handle.emit("backup-restored", backup_id);

    Ok(WorldOperationResult {
        success: true,
        world_name,
        world_path: restore_path.to_string_lossy().to_string(),
        replaced: true,
        was_running,
        backup_path: pre_restore.map(|p| p.to_string_lossy().to_string()),
        warnings: Vec::new(),
    })
}

fn sanitize_file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

#[tauri::command]
pub async fn delete_backup(app_handle: AppHandle, backup_id: String) -> Result<bool, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups.iter().find(|b| b.id == backup_id);

    if let Some(backup) = backup {
        let backup_path = PathBuf::from(&backup.backup_path);

        if backup_path.exists() {
            remove_backup_path(&backup_path).map_err(|e| e.to_string())?;
        }

        crate::database::delete_backup(&app_handle, &backup_id).map_err(|e| e.to_string())?;

        let _ = app_handle.emit("backup-deleted", backup_id);

        Ok(true)
    } else {
        Err("Backup not found".to_string())
    }
}

fn remove_backup_path(path: &std::path::Path) -> std::io::Result<()> {
    if path.is_file() {
        std::fs::remove_file(path)
    } else {
        std::fs::remove_dir_all(path)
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
                backup_path: backup_path.to_string_lossy().to_string(),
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
                        match entry.metadata() {
                            Ok(metadata) => total_size += metadata.len(),
                            Err(e) => errors.push(format!("Metadata error: {}", e)),
                        }
                    }
                }
                Err(e) => {
                    errors.push(format!("Walk error: {}", e));
                }
            }
        }

        if backup.status != "completed" {
            errors.push(format!(
                "El estado del backup es '{}', no 'completed'",
                backup.status
            ));
        }
        if file_count == 0 {
            errors.push("El backup no contiene archivos".to_string());
        }
        if backup.size_bytes > 0 && total_size != backup.size_bytes {
            errors.push(format!(
                "El tamaño del backup cambió (registrado: {}, actual: {})",
                backup.size_bytes, total_size
            ));
        }
        if backup.backup_type == "world" {
            if let Err(e) = validate_world_dir(&backup_path) {
                errors.push(format!("El mundo no es válido: {}", e));
            }
        }

        let is_complete = errors.is_empty();

        Ok(BackupVerificationResult {
            exists: true,
            backup_path: backup_path.to_string_lossy().to_string(),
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
    pub backup_path: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub is_complete: bool,
    pub errors: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::remove_backup_path;

    #[test]
    fn removes_file_and_directory_backups() {
        let root = std::env::temp_dir().join(format!(
            "server-bedrock-backup-delete-test-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("server.properties.bak");
        std::fs::write(&file, "server-name=test").unwrap();
        remove_backup_path(&file).unwrap();
        assert!(!file.exists());

        let directory = root.join("world-backup");
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("level.dat"), "test").unwrap();
        remove_backup_path(&directory).unwrap();
        assert!(!directory.exists());
        std::fs::remove_dir(&root).unwrap();
    }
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
