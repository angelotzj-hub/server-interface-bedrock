use crate::backup_archive::{create_archive, extract_verified_archive, verify_archive};
use crate::database::{add_backup, get_all_backups};
use crate::models::{BackupInfo, WorldOperationResult};
use crate::server::ServerProcessState;
use crate::utils::{copy_dir_all, get_backups_dir};
use crate::worlds::{server_is_running, validate_world_dir};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPolicy {
    pub destination: String,
    pub retention_count: u32,
    pub max_total_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupRotationPlan {
    pub total_count: usize,
    pub total_bytes: u64,
    pub retention_count: u32,
    pub max_total_bytes: u64,
    pub candidates: Vec<BackupInfo>,
}

pub(crate) fn backup_root_for(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let conn = crate::database::get_db_connection(app_handle).map_err(|error| error.to_string())?;
    let destination: String = conn
        .query_row(
            "SELECT destination FROM backup_settings WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let root = if destination.trim().is_empty() {
        get_backups_dir()
    } else {
        PathBuf::from(destination)
    };
    std::fs::create_dir_all(&root).map_err(|error| {
        format!(
            "No se pudo preparar la carpeta de backups {}: {error}",
            root.display()
        )
    })?;
    Ok(root)
}

#[tauri::command]
pub async fn get_backup_policy(app_handle: AppHandle) -> Result<BackupPolicy, String> {
    let conn =
        crate::database::get_db_connection(&app_handle).map_err(|error| error.to_string())?;
    conn.query_row(
        "SELECT destination, retention_count, max_total_bytes FROM backup_settings WHERE id = 1",
        [],
        |row| {
            Ok(BackupPolicy {
                destination: row.get(0)?,
                retention_count: row.get(1)?,
                max_total_bytes: row.get(2)?,
            })
        },
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn set_backup_policy(
    app_handle: AppHandle,
    destination: String,
    retention_count: u32,
    max_total_bytes: u64,
) -> Result<BackupPolicy, String> {
    if !(1..=1000).contains(&retention_count) {
        return Err("La rotación debe conservar entre 1 y 1000 backups".to_string());
    }
    if max_total_bytes != 0 && max_total_bytes < 64 * 1024 * 1024 {
        return Err("El límite debe ser 0 (sin límite) o al menos 64 MiB".to_string());
    }

    let destination = destination.trim().to_string();
    if !destination.is_empty() {
        let path = PathBuf::from(&destination);
        if !path.is_dir() {
            return Err("La carpeta de destino de backups debe existir".to_string());
        }
        let configured =
            crate::database::get_server_config(&app_handle).map_err(|error| error.to_string())?;
        if !configured.server_path.trim().is_empty() {
            let server_root = PathBuf::from(configured.server_path)
                .canonicalize()
                .map_err(|error| format!("No se pudo validar la carpeta del servidor: {error}"))?;
            let backup_root = path
                .canonicalize()
                .map_err(|error| format!("No se pudo validar el destino de backups: {error}"))?;
            if backup_root.starts_with(server_root) {
                return Err(
                    "El destino de backups no puede estar dentro de la carpeta del servidor"
                        .to_string(),
                );
            }
        }
        let probe = path.join(format!(".sbi-write-test-{}", Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
            .map_err(|error| format!("No se puede escribir en el destino de backups: {error}"))?;
        file.write_all(b"test")
            .map_err(|error| format!("No se pudo validar escritura en destino: {error}"))?;
        drop(file);
        std::fs::remove_file(probe)
            .map_err(|error| format!("No se pudo limpiar el archivo de validación: {error}"))?;
    }

    let conn =
        crate::database::get_db_connection(&app_handle).map_err(|error| error.to_string())?;
    conn.execute(
        "UPDATE backup_settings SET destination = ?1, retention_count = ?2, max_total_bytes = ?3 WHERE id = 1",
        rusqlite::params![destination, retention_count, max_total_bytes],
    )
    .map_err(|error| error.to_string())?;
    get_backup_policy(app_handle).await
}

#[tauri::command]
pub async fn get_backup_rotation_plan(app_handle: AppHandle) -> Result<BackupRotationPlan, String> {
    let policy = get_backup_policy(app_handle.clone()).await?;
    let mut backups = get_all_backups(&app_handle)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|backup| backup.status == "completed")
        .collect::<Vec<_>>();
    backups.sort_by(|left, right| left.created_at.cmp(&right.created_at));

    let total_count = backups.len();
    let total_bytes: u64 = backups.iter().map(|backup| backup.size_bytes).sum();
    let mut remaining_count = total_count;
    let mut remaining_bytes = total_bytes;
    let mut candidates = Vec::new();
    for backup in backups {
        let over_count = remaining_count > policy.retention_count as usize;
        let over_size = policy.max_total_bytes > 0 && remaining_bytes > policy.max_total_bytes;
        if !over_count && !over_size {
            break;
        }
        remaining_count = remaining_count.saturating_sub(1);
        remaining_bytes = remaining_bytes.saturating_sub(backup.size_bytes);
        candidates.push(backup);
    }

    Ok(BackupRotationPlan {
        total_count,
        total_bytes,
        retention_count: policy.retention_count,
        max_total_bytes: policy.max_total_bytes,
        candidates,
    })
}

#[tauri::command]
pub async fn apply_backup_rotation(
    app_handle: AppHandle,
    backup_ids: Vec<String>,
) -> Result<usize, String> {
    let plan = get_backup_rotation_plan(app_handle.clone()).await?;
    let allowed = plan
        .candidates
        .iter()
        .map(|backup| backup.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    if backup_ids.iter().any(|id| !allowed.contains(id.as_str())) {
        return Err("La selección contiene backups que no son candidatos de rotación".to_string());
    }

    let backups = get_all_backups(&app_handle).map_err(|error| error.to_string())?;
    for id in &backup_ids {
        let backup = backups
            .iter()
            .find(|backup| &backup.id == id)
            .ok_or_else(|| format!("No se encontró el backup {id}"))?;
        let path = PathBuf::from(&backup.backup_path);
        if path.exists() {
            remove_backup_path(&path)
                .map_err(|error| format!("No se pudo retirar {}: {error}", path.display()))?;
        }
        crate::database::delete_backup(&app_handle, id).map_err(|error| error.to_string())?;
    }
    Ok(backup_ids.len())
}

#[tauri::command]
pub async fn list_backups(app_handle: AppHandle) -> Result<Vec<BackupInfo>, String> {
    crate::database::get_all_backups(&app_handle).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_backup(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    name: String,
    backup_type: String,
    source_path: String,
) -> Result<BackupInfo, String> {
    let source = PathBuf::from(&source_path);

    if !source.exists() {
        return Err("Source path does not exist".to_string());
    }
    if server_is_running(state.inner()) {
        let configured =
            crate::database::get_server_config(&app_handle).map_err(|error| error.to_string())?;
        let server_root = PathBuf::from(configured.server_path);
        let source_root = source.canonicalize().map_err(|error| error.to_string())?;
        let server_root = server_root
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if source_root.starts_with(server_root) {
            return Err(
                "No se comprimirá una ruta del servidor mientras está en uso. Usa el backup en caliente del mundo o detén el servidor."
                    .to_string(),
            );
        }
    }

    let backup_dir = backup_root_for(&app_handle)?.join(&backup_type);
    std::fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;

    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let id = Uuid::new_v4().to_string();
    let backup_name = format!("{}_{}_{}", name, timestamp, &id[..8]);
    let backup_path = backup_dir.join(format!("{backup_name}.zip"));

    let source_is_file = source.is_file();
    let source_clone = source.clone();
    let backup_path_clone = backup_path.clone();
    let verification =
        tokio::task::spawn_blocking(move || create_archive(&source_clone, &backup_path_clone))
            .await
            .map_err(|error| format!("La tarea de backup falló: {error}"))?
            .map_err(|error| {
                let _ = app_handle.emit("backup-failed", format!("{id}: {error}"));
                crate::automation::dispatch_automation_webhook_event(
                    app_handle.clone(),
                    crate::automation::AutomationWebhookEvent::Alert {
                        title: "Falló la creación del backup".to_string(),
                        message: error.to_string(),
                    },
                );
                error
            })?;

    let backup = BackupInfo {
        id: id.clone(),
        name: backup_name,
        backup_type,
        source_path: source_path.clone(),
        backup_path: backup_path.to_string_lossy().to_string(),
        size_bytes: verification.archive_size_bytes,
        status: "completed".to_string(),
        metadata: serde_json::json!({
            "source": source_path,
            "source_is_file": source_is_file,
            "uncompressed_size_bytes": verification.uncompressed_size_bytes,
            "file_count": verification.file_count,
            "archive_sha256": verification.archive_sha256,
        }),
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    add_backup(&app_handle, &backup).map_err(|error| error.to_string())?;
    crate::activity::record_activity_after_action(
        &app_handle,
        &format!("backup_{}", backup.backup_type),
        &backup.backup_path,
    );
    crate::automation::dispatch_automation_webhook_event(
        app_handle.clone(),
        crate::automation::AutomationWebhookEvent::BackupCompleted {
            backup_name: backup.name.clone(),
        },
    );
    let _ = app_handle.emit("backup-completed", id);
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
        return Err("El archivo de la copia de seguridad no existe".to_string());
    }

    let compressed = backup_path
        .extension()
        .is_some_and(|extension| extension == "zip");
    let extracted_path = if compressed {
        let verified = verify_archive(&backup_path)?;
        if verified.archive_size_bytes != backup.size_bytes {
            return Err(
                "El tamaño del archivo ZIP no coincide con el registro del backup".to_string(),
            );
        }
        let staging = backup_root_for(&app_handle)?
            .join("restore-staging")
            .join(Uuid::new_v4().to_string());
        extract_verified_archive(&backup_path, &staging)?;
        Some(staging)
    } else {
        None
    };
    let restore_source = extracted_path.as_deref().unwrap_or(&backup_path);
    if backup.backup_type == "world" && !compressed {
        validate_world_dir(&backup_path)
            .map_err(|e| format!("La copia no es un mundo válido: {}", e))?;
    }
    if backup.backup_type == "world" && compressed {
        validate_world_dir(restore_source)
            .map_err(|e| format!("La copia no es un mundo válido: {}", e))?;
    }

    let restore_path = target_path
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&backup.source_path));
    if restore_path.as_os_str().is_empty() {
        return Err("No se pudo determinar la ruta de destino".to_string());
    }
    let restore_target_is_file = restore_path.is_file();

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
        let pre_restore_dir = backup_root_for(&app_handle)?.join("pre_restore");
        std::fs::create_dir_all(&pre_restore_dir).map_err(|e| e.to_string())?;
        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let pre_restore_path = pre_restore_dir.join(format!(
            "pre_restore_{}_{}.zip",
            sanitize_file_name(&backup.name),
            timestamp
        ));
        let pre_restore_path_clone = pre_restore_path.clone();
        let restore_path_clone = restore_path.clone();
        let verification = tokio::task::spawn_blocking(move || {
            create_archive(&restore_path_clone, &pre_restore_path_clone)
        })
        .await
        .map_err(|error| format!("Falló la creación del backup previo: {error}"))??;
        let pre_backup = BackupInfo {
            id: Uuid::new_v4().to_string(),
            name: format!(
                "pre_restore_{}_{}",
                sanitize_file_name(&backup.name),
                timestamp
            ),
            backup_type: backup.backup_type.clone(),
            source_path: restore_path.to_string_lossy().to_string(),
            backup_path: pre_restore_path.to_string_lossy().to_string(),
            size_bytes: verification.archive_size_bytes,
            status: "completed".to_string(),
            metadata: serde_json::json!({
                "reason": "pre_restore",
                "source_is_file": restore_target_is_file,
                "archive_sha256": verification.archive_sha256,
                "uncompressed_size_bytes": verification.uncompressed_size_bytes,
            }),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        add_backup(&app_handle, &pre_backup).map_err(|error| error.to_string())?;
        Some(pre_restore_path)
    } else {
        None
    };

    let restore_result = (|| -> std::result::Result<(), String> {
        if restore_path.exists() {
            remove_backup_path(&restore_path).map_err(|error| error.to_string())?;
        }
        if compressed && backup.metadata["source_is_file"] == true {
            let file_name = PathBuf::from(&backup.source_path)
                .file_name()
                .ok_or_else(|| {
                    "No se pudo determinar el nombre del archivo restaurado".to_string()
                })?
                .to_owned();
            let extracted_file = restore_source.join(file_name);
            if let Some(parent) = restore_path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            std::fs::copy(extracted_file, &restore_path).map_err(|error| error.to_string())?;
        } else if compressed {
            copy_dir_all(restore_source, &restore_path).map_err(|error| error.to_string())?;
        } else {
            copy_dir_all(&backup_path, &restore_path).map_err(|error| error.to_string())?;
        }
        if backup.backup_type == "world" {
            validate_world_dir(&restore_path).map_err(|error| error.to_string())?;
        }
        Ok(())
    })();

    if let Err(e) = restore_result {
        if let Some(pre) = &pre_restore {
            let rollback_stage = backup_root_for(&app_handle)?
                .join("restore-staging")
                .join(Uuid::new_v4().to_string());
            if extract_verified_archive(pre, &rollback_stage).is_ok() {
                let _ = remove_backup_path(&restore_path);
                if restore_target_is_file {
                    if let Some(name) = restore_path.file_name() {
                        let _ = std::fs::copy(rollback_stage.join(name), &restore_path);
                    }
                } else {
                    let _ = copy_dir_all(&rollback_stage, &restore_path);
                }
                let _ = std::fs::remove_dir_all(&rollback_stage);
            }
        }
        if let Some(staging) = &extracted_path {
            let _ = std::fs::remove_dir_all(staging);
        }
        return Err(format!("No se pudo restaurar la copia: {}", e));
    }
    if let Some(staging) = &extracted_path {
        std::fs::remove_dir_all(staging).map_err(|error| {
            format!("La restauración se completó, pero no se pudo borrar el temporal: {error}")
        })?;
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
                uncompressed_size_bytes: 0,
                file_count: 0,
                archive_sha256: String::new(),
                is_complete: false,
                errors: vec!["No existe el archivo o carpeta del backup".to_string()],
            });
        }

        if backup_path
            .extension()
            .is_some_and(|extension| extension == "zip")
        {
            let verification = verify_archive(&backup_path);
            let mut errors = Vec::new();
            let mut uncompressed_size_bytes = 0;
            let mut file_count = 0;
            let mut archive_sha256 = String::new();
            match verification {
                Ok(result) => {
                    uncompressed_size_bytes = result.uncompressed_size_bytes;
                    file_count = result.file_count;
                    archive_sha256 = result.archive_sha256.clone();
                    if file_count == 0 {
                        errors.push("El backup no contiene archivos".to_string());
                    }
                    if backup.status != "completed" {
                        errors.push(format!(
                            "El estado del backup es '{}', no 'completed'",
                            backup.status
                        ));
                    }
                    if backup.size_bytes != result.archive_size_bytes {
                        errors.push(format!(
                            "El tamaño del ZIP cambió (registrado: {}, actual: {})",
                            backup.size_bytes, result.archive_size_bytes
                        ));
                    }
                    if backup.backup_type == "world" {
                        let staging = backup_root_for(&app_handle)?
                            .join("verify-staging")
                            .join(Uuid::new_v4().to_string());
                        match extract_verified_archive(&backup_path, &staging) {
                            Ok(()) => {
                                if let Err(error) = validate_world_dir(&staging) {
                                    errors.push(format!("El mundo no es válido: {error}"));
                                }
                                if let Err(error) = std::fs::remove_dir_all(&staging) {
                                    errors.push(format!(
                                        "No se pudo limpiar el temporal de verificación: {error}"
                                    ));
                                }
                            }
                            Err(error) => errors.push(error),
                        }
                    }
                }
                Err(error) => errors.push(error),
            }
            return Ok(BackupVerificationResult {
                exists: true,
                backup_path: backup_path.to_string_lossy().to_string(),
                size_bytes: backup.size_bytes,
                uncompressed_size_bytes,
                file_count,
                archive_sha256,
                is_complete: errors.is_empty(),
                errors,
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
            uncompressed_size_bytes: total_size,
            file_count,
            archive_sha256: String::new(),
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
    pub uncompressed_size_bytes: u64,
    pub file_count: usize,
    pub archive_sha256: String,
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
pub async fn create_full_backup(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<BackupInfo, String> {
    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if config.server_path.is_empty() {
        return Err("Server path not configured".to_string());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let backup_name = format!("full_backup_{}", timestamp);

    create_backup(
        app_handle,
        state,
        backup_name,
        "full".to_string(),
        server_dir.to_string_lossy().to_string(),
    )
    .await
}
