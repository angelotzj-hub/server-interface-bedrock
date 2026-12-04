use crate::backup_archive::{create_archive, verify_archive};
use crate::models::BackupInfo;
use crate::server::ServerProcessState;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use tauri::{AppHandle, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PermissionEntry {
    pub xuid: String,
    pub permission: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PermissionFileState {
    pub path: String,
    pub exists: bool,
    pub entries: Vec<PermissionEntry>,
}

#[tauri::command]
pub fn get_player_permissions(app_handle: AppHandle) -> Result<PermissionFileState, String> {
    let path = permissions_path(&app_handle)?;
    if !path.is_file() {
        return Ok(PermissionFileState {
            path: path.to_string_lossy().to_string(),
            exists: false,
            entries: Vec::new(),
        });
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer permissions.json: {error}"))?;
    let entries = parse_permissions(&content)?;
    Ok(PermissionFileState {
        path: path.to_string_lossy().to_string(),
        exists: true,
        entries,
    })
}

#[tauri::command]
pub async fn save_player_permissions(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    entries: Vec<PermissionEntry>,
) -> Result<String, String> {
    if crate::worlds::server_is_running(state.inner()) {
        return Err("Detén el servidor antes de editar permissions.json".to_string());
    }
    let config =
        crate::database::get_server_config(&app_handle).map_err(|error| error.to_string())?;
    if config.readonly_mode {
        return Err("El modo de solo lectura está activado".to_string());
    }
    validate_permissions(&entries)?;

    let path = permissions_path(&app_handle)?;
    let source_exists = path.is_file();
    let original = if source_exists {
        std::fs::read_to_string(&path)
            .map_err(|error| format!("No se pudo leer permissions.json: {error}"))?
    } else {
        "[]".to_string()
    };
    let backup_root = crate::backups::backup_root_for(&app_handle)?;
    let backup_dir = backup_root.join("config");
    std::fs::create_dir_all(&backup_dir).map_err(|error| error.to_string())?;
    let id = Uuid::new_v4().to_string();
    let snapshot = backup_dir.join(format!(".permissions-{id}.json"));
    std::fs::write(&snapshot, original.as_bytes())
        .map_err(|error| format!("No se pudo preparar el backup previo: {error}"))?;
    let archive_path = backup_dir.join(format!("permissions-{id}.zip"));
    let archive_path_for_task = archive_path.clone();
    let snapshot_for_task = snapshot.clone();
    let verification = tokio::task::spawn_blocking(move || {
        create_archive(&snapshot_for_task, &archive_path_for_task)
    })
    .await
    .map_err(|error| format!("Falló la tarea de backup: {error}"))??;
    std::fs::remove_file(&snapshot)
        .map_err(|error| format!("No se pudo limpiar el temporal del backup: {error}"))?;
    let verified = verify_archive(&archive_path)?;
    if verified.archive_sha256 != verification.archive_sha256 {
        return Err("El hash del backup de permissions.json no coincide".to_string());
    }

    let backup = BackupInfo {
        id: id.clone(),
        name: format!("permissions.json previo {id}"),
        backup_type: "config".to_string(),
        source_path: path.to_string_lossy().to_string(),
        backup_path: archive_path.to_string_lossy().to_string(),
        size_bytes: verification.archive_size_bytes,
        status: "completed".to_string(),
        metadata: serde_json::json!({
            "purpose": "permissions_before_save",
            "source_missing": !source_exists,
            "archive_sha256": verification.archive_sha256,
            "uncompressed_size_bytes": verification.uncompressed_size_bytes,
        }),
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    crate::database::add_backup(&app_handle, &backup)
        .map_err(|error| format!("El backup existe, pero no se pudo registrar: {error}"))?;

    let serialized = serde_json::to_vec_pretty(&entries)
        .map_err(|error| format!("No se pudo serializar permissions.json: {error}"))?;
    let temporary = path.with_file_name(format!("permissions.{id}.tmp"));
    std::fs::write(&temporary, serialized)
        .map_err(|error| format!("No se pudo preparar permissions.json: {error}"))?;
    std::fs::rename(&temporary, &path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        format!("No se pudo guardar permissions.json: {error}")
    })?;
    crate::activity::record_activity_after_action(
        &app_handle,
        "player_permissions_updated",
        &format!(
            "{} entradas; backup={}",
            entries.len(),
            archive_path.display()
        ),
    );
    Ok(archive_path.to_string_lossy().to_string())
}

fn permissions_path(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let config =
        crate::database::get_server_config(app_handle).map_err(|error| error.to_string())?;
    if config.server_path.trim().is_empty() {
        return Err("Configura la carpeta del servidor primero".to_string());
    }
    let server = PathBuf::from(config.server_path);
    if !server.is_dir() {
        return Err(format!(
            "La carpeta del servidor no existe: {}",
            server.display()
        ));
    }
    Ok(server.join("permissions.json"))
}

fn parse_permissions(content: &str) -> Result<Vec<PermissionEntry>, String> {
    let entries: Vec<PermissionEntry> = serde_json::from_str(content)
        .map_err(|error| format!("permissions.json no es JSON válido: {error}"))?;
    validate_permissions(&entries)?;
    Ok(entries)
}

fn validate_permissions(entries: &[PermissionEntry]) -> Result<(), String> {
    let mut xuids = HashSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let xuid = entry.xuid.trim();
        if xuid.is_empty()
            || xuid.len() > 32
            || !xuid.chars().all(|character| character.is_ascii_digit())
        {
            return Err(format!(
                "XUID inválido en la fila {}: debe contener solo dígitos",
                index + 1
            ));
        }
        if !xuids.insert(xuid.to_string()) {
            return Err(format!("XUID duplicado: {xuid}"));
        }
        if !matches!(entry.permission.as_str(), "visitor" | "member" | "operator") {
            return Err(format!(
                "Nivel de permiso inválido para {xuid}; usa visitor, member u operator"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{PermissionEntry, parse_permissions, validate_permissions};

    #[test]
    fn validates_example_permission_levels_and_xuids() {
        let entries = vec![PermissionEntry {
            xuid: "1234567890".to_string(),
            permission: "operator".to_string(),
        }];
        assert!(validate_permissions(&entries).is_ok());
        assert!(
            validate_permissions(&[PermissionEntry {
                xuid: "not-an-xuid".to_string(),
                permission: "operator".to_string(),
            }])
            .is_err()
        );
    }

    #[test]
    fn rejects_duplicate_xuids_and_invalid_json_entries() {
        let duplicate = vec![
            PermissionEntry {
                xuid: "123".to_string(),
                permission: "member".to_string(),
            },
            PermissionEntry {
                xuid: "123".to_string(),
                permission: "operator".to_string(),
            },
        ];
        assert!(validate_permissions(&duplicate).is_err());
        assert!(parse_permissions(r#"[{"xuid":"1","permission":"admin"}]"#).is_err());
    }
}
