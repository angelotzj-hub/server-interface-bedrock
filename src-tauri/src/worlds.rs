use crate::backup_archive::{create_archive, extract_verified_archive};
use crate::database::{
    add_backup, add_world, delete_backup, delete_world, get_all_backups, get_all_worlds,
    get_server_config, update_backup_status, update_world,
};
use crate::models::{BackupInfo, McworldInspection, WorldInfo, WorldOperationResult};
use crate::server::{
    ServerProcessState, is_process_running_sysinfo, read_server_properties, start_server,
    stop_server,
};
use crate::utils::{calculate_dir_size, copy_dir_all, extract_zip_safe, get_cache_dir};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

// ---------------------------------------------------------------- utilities

pub(crate) fn server_dir(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let config = get_server_config(app_handle).map_err(|e| e.to_string())?;
    if config.server_path.trim().is_empty() {
        return Err("Ruta del servidor no configurada".to_string());
    }
    let dir = dunce::simplified(&PathBuf::from(&config.server_path)).to_path_buf();
    if !dir.exists() {
        return Err(format!(
            "La carpeta del servidor no existe: {}",
            dir.display()
        ));
    }
    Ok(dir)
}

pub(crate) fn active_level_name(server: &Path) -> Option<String> {
    read_server_properties(server)
        .ok()
        .and_then(|p| p.get("level-name").cloned())
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
}

pub(crate) fn validate_world_dir(path: &Path) -> Result<()> {
    if !path.is_dir() {
        bail!("No existe la carpeta del mundo: {}", path.display());
    }
    let level = path.join("level.dat");
    let meta = std::fs::metadata(&level)
        .with_context(|| format!("El mundo no contiene level.dat: {}", path.display()))?;
    if meta.len() == 0 {
        bail!("level.dat está vacío en: {}", path.display());
    }
    Ok(())
}

/// Reject names that would escape `worlds/` or are invalid on Windows.
pub(crate) fn sanitize_world_name(name: &str) -> Result<String> {
    let trimmed = name.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        bail!("El nombre del mundo no puede estar vacío");
    }
    if trimmed.chars().count() > 80 {
        bail!("El nombre del mundo es demasiado largo (máximo 80 caracteres)");
    }
    if trimmed.chars().any(|c| {
        matches!(
            c,
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        )
    }) {
        bail!("El nombre del mundo no puede contener \\ / : * ? \" < > |");
    }
    let base = trimmed
        .split('.')
        .next()
        .unwrap_or(trimmed)
        .to_ascii_uppercase();
    if matches!(
        base.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        bail!("'{}' es un nombre reservado de Windows", trimmed);
    }
    Ok(trimmed.to_string())
}

fn unique_world_name(worlds_root: &Path, base: &str) -> String {
    if !worlds_root.join(base).exists() {
        return base.to_string();
    }
    for n in 2..10_000 {
        let candidate = format!("{} ({})", base, n);
        if !worlds_root.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{} {}", base, Uuid::new_v4())
}

/// A `.mcworld` is a ZIP with `level.dat` at the root, or with a single
/// top-level folder that contains it.
fn find_world_root(dir: &Path) -> Result<PathBuf> {
    if dir.join("level.dat").is_file() {
        return Ok(dir.to_path_buf());
    }
    let mut candidates = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() && path.join("level.dat").is_file() {
            candidates.push(path);
        }
    }
    match candidates.len() {
        1 => Ok(candidates.remove(0)),
        0 => bail!("El archivo no contiene ningún level.dat"),
        _ => bail!("El archivo contiene varios mundos; extrae e importa uno solo"),
    }
}

fn sanitize_suggested_name(archive: &Path) -> String {
    let stem = archive
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Mundo importado");
    sanitize_world_name(stem).unwrap_or_else(|_| "Mundo importado".to_string())
}

/// Extract and validate a world archive into `worlds_root`.
/// Returns `(final_name, destination, replaced_existing)`.
/// The caller is responsible for backing up an existing destination first
/// when `mode == "replace"`.
pub(crate) fn import_world_archive(
    archive: &Path,
    worlds_root: &Path,
    requested_name: &str,
    mode: &str,
) -> Result<(String, PathBuf, bool)> {
    if !archive.is_file() {
        bail!("El archivo no existe: {}", archive.display());
    }

    let mut name = sanitize_world_name(requested_name)?;
    let mut dest = worlds_root.join(&name);
    let mut replaced = false;

    if dest.exists() {
        match mode {
            "replace" => {
                replaced = true;
            }
            "rename" => {
                name = unique_world_name(worlds_root, &name);
                dest = worlds_root.join(&name);
            }
            "cancel" | "ask" => {
                bail!(
                    "El mundo '{}' ya existe. Elige reemplazarlo o cambiar el nombre.",
                    name
                );
            }
            other => bail!("Modo de conflicto desconocido: {}", other),
        }
    }

    let temp = get_cache_dir().join(format!("mcworld_{}", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        extract_zip_safe(archive, &temp)?;
        let root = find_world_root(&temp)?;
        validate_world_dir(&root)?;

        if replaced {
            std::fs::remove_dir_all(&dest)
                .with_context(|| format!("No se pudo reemplazar {}", dest.display()))?;
        }
        std::fs::create_dir_all(worlds_root)?;
        copy_dir_all(&root, &dest)?;
        validate_world_dir(&dest)?;
        Ok(())
    })();

    let _ = std::fs::remove_dir_all(&temp);
    result?;
    Ok((name, dest, replaced))
}

// ---------------------------------------------------------- save coordination

pub(crate) fn server_is_running(state: &ServerProcessState) -> bool {
    let pid = *state.pid.lock().unwrap();
    pid.map(is_process_running_sysinfo).unwrap_or(false)
}

async fn send_server_line(state: &ServerProcessState, line: &str) -> Result<()> {
    let mut guard = state.stdin.lock().await;
    let stdin = guard
        .as_mut()
        .ok_or_else(|| anyhow::anyhow!("El servidor no tiene stdin disponible"))?;
    stdin.write_all(format!("{}\n", line).as_bytes()).await?;
    stdin.flush().await?;
    Ok(())
}

/// Interpret one line of the `save query` response.
/// `Some(true)` = ready to copy, `Some(false)` = still saving, `None` = unrelated.
pub(crate) fn classify_save_query_line(line: &str) -> Option<bool> {
    let lower = line.to_ascii_lowercase();
    if lower.contains("files are now ready to be copied") {
        Some(true)
    } else if lower.contains("previous save is still in progress")
        || lower.contains("saving is still in progress")
    {
        Some(false)
    } else {
        None
    }
}

async fn wait_for_save_state(
    state: &ServerProcessState,
    from_seq: u64,
    timeout: Duration,
) -> Option<bool> {
    let start = Instant::now();
    let mut checked_seq = from_seq;
    loop {
        let seq = state.output_seq.load(Ordering::SeqCst);
        if seq > checked_seq {
            let lines: Vec<String> = state.last_lines.lock().unwrap().iter().cloned().collect();
            let new_count = (seq - checked_seq).min(lines.len() as u64) as usize;
            let first_new = lines.len().saturating_sub(new_count);
            for line in lines.iter().skip(first_new) {
                if let Some(ready) = classify_save_query_line(&line) {
                    return Some(ready);
                }
            }
            checked_seq = seq;
        }
        if start.elapsed() >= timeout {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// Bedrock hot backup: `save hold`, poll `save query` until the data is ready,
/// copy, then ALWAYS `save resume` (even if the copy failed).
async fn hot_backup_world(
    state: &ServerProcessState,
    source: &Path,
    destination: &Path,
) -> Result<()> {
    send_server_line(state, "save hold")
        .await
        .context("No se pudo enviar 'save hold'")?;
    tokio::time::sleep(Duration::from_millis(500)).await;

    let mut ready = false;
    let deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        let seq = state.output_seq.load(Ordering::SeqCst);
        if send_server_line(state, "save query").await.is_err() {
            break;
        }
        match wait_for_save_state(state, seq, Duration::from_secs(8)).await {
            Some(true) => {
                ready = true;
                break;
            }
            Some(false) | None => {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }

    let copy_result = if ready {
        let source = source.to_path_buf();
        let destination = destination.to_path_buf();
        match tokio::task::spawn_blocking(move || copy_dir_all(&source, &destination)).await {
            Ok(result) => result,
            Err(e) => Err(anyhow::anyhow!("La tarea de copia se interrumpió: {}", e)),
        }
    } else {
        Err(anyhow::anyhow!(
            "El servidor no confirmó que los datos estuvieran listos para copiar en 120 s"
        ))
    };

    // Never leave the world locked.
    let _ = send_server_line(state, "save resume").await;

    copy_result
}

// -------------------------------------------------------------- backup helper

fn unique_backup_path(dir: &Path, base: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{base}.zip"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{} ({}).zip", base, n));
        n += 1;
    }
    candidate
}

pub(crate) async fn backup_world_path(
    app_handle: &AppHandle,
    state: &ServerProcessState,
    name: &str,
    source: &Path,
    metadata: serde_json::Value,
    hot: bool,
) -> Result<BackupInfo, String> {
    if !source.exists() {
        return Err(format!("La carpeta no existe: {}", source.display()));
    }

    let backup_root = crate::backups::backup_root_for(app_handle)?.join("worlds");
    std::fs::create_dir_all(&backup_root).map_err(|e| e.to_string())?;

    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let safe_name = sanitize_world_name(name).unwrap_or_else(|_| "mundo".to_string());
    let id = Uuid::new_v4().to_string();
    let backup_path = unique_backup_path(&backup_root, &format!("{}_{}", safe_name, timestamp));
    let staging_path = backup_root.join(format!(".staging_{id}"));
    if staging_path.exists() {
        return Err("Ya existe una carpeta temporal con ese identificador".to_string());
    }

    let mut backup = BackupInfo {
        id: id.clone(),
        name: backup_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("backup.zip")
            .trim_end_matches(".zip")
            .to_string(),
        backup_type: "world".to_string(),
        source_path: source.to_string_lossy().to_string(),
        backup_path: backup_path.to_string_lossy().to_string(),
        size_bytes: 0,
        status: "in_progress".to_string(),
        metadata,
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    add_backup(app_handle, &backup).map_err(|e| e.to_string())?;

    let result = if hot {
        hot_backup_world(state, source, &staging_path).await
    } else {
        let source = source.to_path_buf();
        let destination = staging_path.clone();
        match tokio::task::spawn_blocking(move || copy_dir_all(&source, &destination)).await {
            Ok(result) => result,
            Err(e) => Err(anyhow::anyhow!("La tarea de copia se interrumpió: {}", e)),
        }
    };

    match result {
        Ok(()) => {
            if let Err(e) = validate_world_dir(&staging_path) {
                let _ = update_backup_status(app_handle, &backup.id, "failed");
                let _ = std::fs::remove_dir_all(&staging_path);
                let _ = app_handle.emit(
                    "backup-failed",
                    format!("{}: copia incompleta ({})", backup.id, e),
                );
                return Err(format!("La copia de seguridad quedó incompleta: {}", e));
            }
            let source = staging_path.clone();
            let destination = backup_path.clone();
            let verification =
                tokio::task::spawn_blocking(move || create_archive(&source, &destination))
                    .await
                    .map_err(|error| format!("La tarea de compresión se interrumpió: {error}"))?;
            let verification = match verification {
                Ok(verification) => verification,
                Err(error) => {
                    let _ = update_backup_status(app_handle, &backup.id, "failed");
                    let _ = std::fs::remove_dir_all(&staging_path);
                    let _ = app_handle.emit("backup-failed", format!("{}: {}", backup.id, error));
                    return Err(format!("No se pudo comprimir el backup: {error}"));
                }
            };
            if let Err(error) = std::fs::remove_dir_all(&staging_path) {
                let _ = update_backup_status(app_handle, &backup.id, "failed");
                return Err(format!(
                    "El ZIP se verificó, pero no se pudo retirar el temporal {}: {error}",
                    staging_path.display()
                ));
            }
            backup.size_bytes = verification.archive_size_bytes;
            backup.status = "completed".to_string();
            backup.metadata = serde_json::json!({
                "world_id": backup.metadata.get("world_id"),
                "world_name": backup.metadata.get("world_name"),
                "hot": hot,
                "archive_sha256": verification.archive_sha256,
                "uncompressed_size_bytes": verification.uncompressed_size_bytes,
                "file_count": verification.file_count,
            });
            let _ = update_backup_status(app_handle, &backup.id, "completed");
            if let Ok(conn) = crate::database::get_db_connection(app_handle) {
                let _ = conn.execute(
                    "UPDATE backups SET size_bytes = ?1, metadata = ?2 WHERE id = ?3",
                    rusqlite::params![
                        backup.size_bytes,
                        serde_json::to_string(&backup.metadata).unwrap_or_default(),
                        backup.id
                    ],
                );
            }
            crate::activity::record_activity_after_action(
                app_handle,
                "backup_world",
                &backup.backup_path,
            );
            crate::automation::dispatch_automation_webhook_event(
                app_handle.clone(),
                crate::automation::AutomationWebhookEvent::BackupCompleted {
                    backup_name: backup.name.clone(),
                },
            );
            let _ = app_handle.emit("backup-completed", backup.id.clone());
            Ok(backup)
        }
        Err(e) => {
            let _ = update_backup_status(app_handle, &backup.id, "failed");
            let _ = std::fs::remove_dir_all(&staging_path);
            let _ = app_handle.emit("backup-failed", format!("{}: {}", backup.id, e));
            crate::automation::dispatch_automation_webhook_event(
                app_handle.clone(),
                crate::automation::AutomationWebhookEvent::Alert {
                    title: "Falló la creación del backup".to_string(),
                    message: e.to_string(),
                },
            );
            Err(format!("No se pudo crear la copia de seguridad: {}", e))
        }
    }
}

// ------------------------------------------------------------------- commands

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
    state: State<'_, ServerProcessState>,
    world_id: String,
) -> Result<BackupInfo, String> {
    let worlds = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    let world = worlds
        .iter()
        .find(|w| w.id == world_id)
        .ok_or_else(|| "Mundo no encontrado".to_string())?;

    let hot = server_is_running(state.inner());
    let metadata = serde_json::json!({
        "world_id": world.id,
        "world_name": world.name,
        "hot": hot,
    });

    backup_world_path(
        &app_handle,
        state.inner(),
        &world.name,
        Path::new(&world.path),
        metadata,
        hot,
    )
    .await
}

#[tauri::command]
pub async fn create_hold_backup(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    world_id: String,
) -> Result<BackupInfo, String> {
    if !server_is_running(state.inner()) {
        return Err("El backup en caliente requiere que el servidor esté en ejecución".to_string());
    }

    let worlds = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    let world = worlds
        .iter()
        .find(|world| world.id == world_id)
        .ok_or_else(|| "Mundo no encontrado".to_string())?;
    if !world.is_active {
        return Err("El backup en caliente solo está disponible para el mundo activo".to_string());
    }

    create_world_backup(app_handle, state, world_id).await
}

#[tauri::command]
pub async fn restore_world_backup(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    backup_id: String,
) -> Result<WorldOperationResult, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups
        .iter()
        .find(|b| b.id == backup_id)
        .ok_or_else(|| "Copia de seguridad no encontrada".to_string())?;

    if backup.backup_type != "world" {
        return Err("La copia seleccionada no es un backup de mundo".to_string());
    }
    let verification = crate::backups::verify_backup(app_handle.clone(), backup_id.clone()).await?;
    if !verification.is_complete {
        return Err(format!(
            "La copia no superó la validación de integridad: {}",
            verification.errors.join("; ")
        ));
    }

    let backup_path = PathBuf::from(&backup.backup_path);
    let extracted_path = if backup_path
        .extension()
        .is_some_and(|extension| extension == "zip")
    {
        let staging = crate::backups::backup_root_for(&app_handle)?
            .join("restore-staging")
            .join(Uuid::new_v4().to_string());
        extract_verified_archive(&backup_path, &staging)?;
        Some(staging)
    } else {
        None
    };
    let restore_source = extracted_path.as_deref().unwrap_or(&backup_path);
    if let Err(error) = validate_world_dir(restore_source) {
        if let Some(staging) = &extracted_path {
            let _ = std::fs::remove_dir_all(staging);
        }
        return Err(format!("La copia de seguridad no es válida: {}", error));
    }

    let server = server_dir(&app_handle)?;
    let world_name = backup
        .metadata
        .get("world_name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            Path::new(&backup.source_path)
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string())
        })
        .ok_or_else(|| "No se pudo determinar el nombre del mundo".to_string())?;

    let source = if Path::new(&backup.source_path).join("level.dat").is_file() {
        PathBuf::from(&backup.source_path)
    } else {
        server.join("worlds").join(&world_name)
    };

    let was_running = server_is_running(state.inner());
    if was_running {
        let _ = stop_server(app_handle.clone(), state.clone()).await;
        let mut waited = 0;
        while server_is_running(state.inner()) && waited < 20 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            waited += 1;
        }
        if server_is_running(state.inner()) {
            if let Some(staging) = &extracted_path {
                let _ = std::fs::remove_dir_all(staging);
            }
            return Err("No se pudo detener el servidor para restaurar el mundo".to_string());
        }
    }

    // Never overwrite without a safety copy of the current state.
    let pre_restore = if source.exists() {
        let metadata = serde_json::json!({
            "reason": "pre_restore",
            "world_name": world_name,
            "restored_backup": backup.id,
        });
        match backup_world_path(
            &app_handle,
            state.inner(),
            &format!("{}_pre_restore", world_name),
            &source,
            metadata,
            false,
        )
        .await
        {
            Ok(b) => Some(PathBuf::from(b.backup_path)),
            Err(e) => return Err(format!("No se pudo respaldar el mundo actual: {}", e)),
        }
    } else {
        None
    };

    let restore_result = (|| -> Result<()> {
        if source.exists() {
            std::fs::remove_dir_all(&source)?;
        }
        copy_dir_all(restore_source, &source)?;
        validate_world_dir(&source)?;
        Ok(())
    })();

    if let Err(e) = restore_result {
        // Try to put the pre-restore world back.
        if let Some(pre) = &pre_restore {
            let rollback_stage = crate::backups::backup_root_for(&app_handle)?
                .join("restore-staging")
                .join(Uuid::new_v4().to_string());
            if extract_verified_archive(pre, &rollback_stage).is_ok() {
                let _ = std::fs::remove_dir_all(&source);
                let _ = copy_dir_all(&rollback_stage, &source);
                let _ = std::fs::remove_dir_all(&rollback_stage);
            }
        }
        if let Some(staging) = &extracted_path {
            let _ = std::fs::remove_dir_all(staging);
        }
        return Err(format!("No se pudo restaurar el mundo: {}", e));
    }
    if let Some(staging) = &extracted_path {
        std::fs::remove_dir_all(staging).map_err(|error| {
            format!("Se restauró el mundo, pero no se pudo retirar el temporal: {error}")
        })?;
    }

    let _ = scan_worlds(app_handle.clone()).await;
    let _ = app_handle.emit("world-restored", &world_name);

    Ok(WorldOperationResult {
        success: true,
        world_name,
        world_path: source.to_string_lossy().to_string(),
        replaced: true,
        was_running,
        backup_path: pre_restore.map(|p| p.to_string_lossy().to_string()),
        warnings: Vec::new(),
    })
}

/// Switch the world used by the server (`level-name`).
/// Backs up the current world first and restarts the server if it is running.
#[tauri::command]
pub async fn set_world_active(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    world_id: String,
    restart: Option<bool>,
) -> Result<WorldOperationResult, String> {
    let server = server_dir(&app_handle)?;
    let worlds = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    let world = worlds
        .iter()
        .find(|w| w.id == world_id)
        .ok_or_else(|| "Mundo no encontrado".to_string())?;

    let world_path = PathBuf::from(&world.path);
    validate_world_dir(&world_path).map_err(|e| e.to_string())?;

    let current = active_level_name(&server);
    if current.as_deref() == Some(world.name.as_str()) {
        return Err(format!("El mundo '{}' ya está activo", world.name));
    }

    let was_running = server_is_running(state.inner());
    let mut warnings = Vec::new();
    let mut backup_path = None;

    if let Some(current_name) = &current {
        if let Some(current_world) = worlds.iter().find(|w| &w.name == current_name) {
            let metadata = serde_json::json!({
                "reason": "before_world_change",
                "world_name": current_world.name,
                "new_world": world.name,
            });
            match backup_world_path(
                &app_handle,
                state.inner(),
                &current_world.name,
                Path::new(&current_world.path),
                metadata,
                was_running,
            )
            .await
            {
                Ok(b) => backup_path = Some(b.backup_path),
                Err(e) => warnings.push(format!(
                    "No se pudo respaldar el mundo actual antes del cambio: {}",
                    e
                )),
            }
        }
    }

    update_level_name(&server, &world.name)?;

    if was_running && restart.unwrap_or(true) {
        let _ = stop_server(app_handle.clone(), state.clone()).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        if let Err(e) = start_server(app_handle.clone(), state.clone()).await {
            warnings.push(format!(
                "El mundo se cambió, pero no se pudo reiniciar el servidor: {}",
                e
            ));
        }
    }

    let _ = scan_worlds(app_handle.clone()).await;
    let _ = app_handle.emit("world-activated", &world.name);

    Ok(WorldOperationResult {
        success: true,
        world_name: world.name.clone(),
        world_path: world_path.to_string_lossy().to_string(),
        replaced: false,
        was_running,
        backup_path,
        warnings,
    })
}

pub(crate) fn update_level_name(server: &Path, name: &str) -> Result<(), String> {
    let props_path = server.join("server.properties");
    let content = std::fs::read_to_string(&props_path)
        .map_err(|e| format!("No se pudo leer server.properties: {}", e))?;

    let mut output = String::with_capacity(content.len() + name.len() + 16);
    let mut found = false;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if !found && trimmed.starts_with("level-name") {
            if let Some((key, _)) = trimmed.split_once('=') {
                if key.trim() == "level-name" {
                    output.push_str(&format!("level-name={}\n", name));
                    found = true;
                    continue;
                }
            }
        }
        output.push_str(line);
        output.push('\n');
    }
    if !found {
        output.push_str(&format!("level-name={}\n", name));
    }

    // Write a temporary file and rename it so a crash cannot leave a half file.
    let temp = props_path.with_extension("properties.tmp");
    std::fs::write(&temp, output)
        .map_err(|e| format!("No se pudo escribir server.properties: {}", e))?;
    std::fs::rename(&temp, &props_path)
        .map_err(|e| format!("No se pudo reemplazar server.properties: {}", e))?;
    Ok(())
}

#[tauri::command]
pub async fn inspect_mcworld(
    app_handle: AppHandle,
    path: String,
) -> Result<McworldInspection, String> {
    let archive = PathBuf::from(&path);
    let suggested = sanitize_suggested_name(&archive);

    if !archive.is_file() {
        return Ok(McworldInspection {
            valid: false,
            suggested_name: suggested,
            exists: false,
            level_dat: false,
            file_count: 0,
            error: Some(format!("El archivo no existe: {}", path)),
        });
    }

    let server = match server_dir(&app_handle) {
        Ok(server) => server,
        Err(e) => {
            return Ok(McworldInspection {
                valid: false,
                suggested_name: suggested,
                exists: false,
                level_dat: false,
                file_count: 0,
                error: Some(e),
            });
        }
    };

    let temp = get_cache_dir().join(format!("inspect_{}", Uuid::new_v4()));
    let result = (|| -> Result<McworldInspection> {
        let files = extract_zip_safe(&archive, &temp)?;
        let root = find_world_root(&temp)?;
        let level_ok = root
            .join("level.dat")
            .metadata()
            .map(|m| m.len() > 0)
            .unwrap_or(false);
        let folder_name = if root == temp {
            suggested
        } else {
            root.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| sanitize_world_name(n).ok())
                .unwrap_or(suggested)
        };
        let exists = server.join("worlds").join(&folder_name).exists();
        Ok(McworldInspection {
            valid: level_ok,
            suggested_name: folder_name,
            exists,
            level_dat: level_ok,
            file_count: files.len(),
            error: if level_ok {
                None
            } else {
                Some("El archivo no contiene un level.dat válido".to_string())
            },
        })
    })();

    let _ = std::fs::remove_dir_all(&temp);
    result.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_mcworld(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    path: String,
    name: String,
    mode: String,
) -> Result<WorldOperationResult, String> {
    let server = server_dir(&app_handle)?;
    let archive = PathBuf::from(&path);
    if !archive.is_file() {
        return Err(format!("El archivo no existe: {}", path));
    }

    let requested = if name.trim().is_empty() {
        sanitize_suggested_name(&archive)
    } else {
        name.trim().to_string()
    };
    let target_name = sanitize_world_name(&requested).map_err(|e| e.to_string())?;

    let worlds_root = server.join("worlds");
    std::fs::create_dir_all(&worlds_root).map_err(|e| e.to_string())?;

    let dest = worlds_root.join(&target_name);
    let active = active_level_name(&server);
    let was_running = server_is_running(state.inner());

    if was_running && active.as_deref() == Some(target_name.as_str()) {
        return Err(
            "El mundo que intentas reemplazar está en uso por el servidor. Detenlo antes de importar."
                .to_string(),
        );
    }

    let mut backup_path = None;
    if dest.exists() && mode == "replace" {
        let metadata = serde_json::json!({
            "reason": "before_import_replace",
            "world_name": target_name,
            "archive": path,
        });
        let backup = backup_world_path(
            &app_handle,
            state.inner(),
            &target_name,
            &dest,
            metadata,
            was_running,
        )
        .await?;
        backup_path = Some(backup.backup_path);
    }

    let (final_name, destination, replaced) =
        import_world_archive(&archive, &worlds_root, &target_name, &mode)
            .map_err(|e| format!("No se pudo importar el mundo: {}", e))?;

    let _ = scan_worlds(app_handle.clone()).await;
    let _ = app_handle.emit("world-imported", &final_name);

    let mut warnings = Vec::new();
    if was_running {
        warnings.push(
            "El servidor sigue en ejecución; reinícialo para cargar el mundo nuevo.".to_string(),
        );
    }

    Ok(WorldOperationResult {
        success: true,
        world_name: final_name,
        world_path: destination.to_string_lossy().to_string(),
        replaced,
        was_running,
        backup_path,
        warnings,
    })
}

#[tauri::command]
pub async fn delete_world_backup(app_handle: AppHandle, backup_id: String) -> Result<bool, String> {
    let backups = get_all_backups(&app_handle).map_err(|e| e.to_string())?;
    let backup = backups.iter().find(|b| b.id == backup_id);

    if let Some(backup) = backup {
        let backup_path = PathBuf::from(&backup.backup_path);

        if backup_path.exists() {
            if backup_path.is_file() {
                std::fs::remove_file(&backup_path).map_err(|e| e.to_string())?;
            } else {
                std::fs::remove_dir_all(&backup_path).map_err(|e| e.to_string())?;
            }
        }

        delete_backup(&app_handle, &backup_id).map_err(|e| e.to_string())?;

        let _ = app_handle.emit("backup-deleted", backup_id);

        Ok(true)
    } else {
        Err("Backup Not Found".to_string())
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
        Err("World Not Found".to_string())
    }
}

#[tauri::command]
pub async fn scan_worlds(app_handle: AppHandle) -> Result<Vec<WorldInfo>, String> {
    let config = get_server_config(&app_handle).map_err(|e| e.to_string())?;
    if config.server_path.trim().is_empty() {
        return Ok(Vec::new());
    }
    let server = server_dir(&app_handle)?;
    let worlds_dir = server.join("worlds");

    let existing = get_all_worlds(&app_handle).map_err(|e| e.to_string())?;
    let active = active_level_name(&server);

    let mut found_worlds = Vec::new();
    if worlds_dir.exists() {
        for entry in std::fs::read_dir(&worlds_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if !path.is_dir() || !path.join("level.dat").is_file() {
                continue;
            }

            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Unknown")
                .to_string();
            let size = calculate_dir_size(&path).unwrap_or(0);

            let previous = existing
                .iter()
                .find(|w| Path::new(&w.path) == path)
                .cloned();
            let updated_at = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
                .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
            let created_at = previous
                .as_ref()
                .map(|w| w.created_at.clone())
                .unwrap_or_else(|| updated_at.clone());

            let world = WorldInfo {
                id: previous
                    .as_ref()
                    .map(|w| w.id.clone())
                    .unwrap_or_else(|| Uuid::new_v4().to_string()),
                name: name.clone(),
                path: path.to_string_lossy().to_string(),
                is_active: active.as_deref() == Some(name.as_str()),
                game_mode: None,
                difficulty: None,
                level_type: None,
                seed: None,
                version: None,
                size_bytes: size,
                created_at,
                updated_at,
            };

            if previous.is_some() {
                let _ = update_world(&app_handle, &world);
            } else {
                let _ = add_world(&app_handle, &world);
            }
            found_worlds.push(world);
        }
    }

    // Remove stale DB rows that point inside worlds/ but no longer exist.
    for old in &existing {
        let old_path = Path::new(&old.path);
        if old_path.starts_with(&worlds_dir)
            && !found_worlds.iter().any(|w| Path::new(&w.path) == old_path)
        {
            let _ = delete_world(&app_handle, &old.id);
        }
    }

    found_worlds.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(found_worlds)
}

// ------------------------------------------------------------------ unit tests

#[cfg(test)]
mod world_tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tonanzi_world_test_{}_{}", tag, Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_world(path: &Path) {
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(path.join("level.dat"), b"\x1f\x8b\x08\x00fake").unwrap();
        std::fs::create_dir_all(path.join("db")).unwrap();
        std::fs::write(path.join("db").join("CURRENT"), b"ok").unwrap();
    }

    fn make_mcworld(zip_path: &Path, nested: bool) {
        use zip::write::FileOptions;
        let file = std::fs::File::create(zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let prefix = if nested { "My World/" } else { "" };
        zip.start_file(format!("{}level.dat", prefix), FileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, b"\x1f\x8b\x08\x00fake").unwrap();
        zip.start_file(format!("{}db/CURRENT", prefix), FileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, b"ok").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn rejects_unsafe_names() {
        assert!(sanitize_world_name("").is_err());
        assert!(sanitize_world_name("..").is_err());
        assert!(sanitize_world_name("a/b").is_err());
        assert!(sanitize_world_name("a\\b").is_err());
        assert!(sanitize_world_name("C:evil").is_err());
        assert!(sanitize_world_name("CON").is_err());
        assert_eq!(sanitize_world_name("  Mi Mundo  ").unwrap(), "Mi Mundo");
    }

    #[test]
    fn imports_root_and_nested_mcworld() {
        let root = temp_dir("import");
        let worlds = root.join("worlds");
        std::fs::create_dir_all(&worlds).unwrap();

        let flat = root.join("flat.mcworld");
        make_mcworld(&flat, false);
        let (name, dest, replaced) = import_world_archive(&flat, &worlds, "Flat", "ask").unwrap();
        assert_eq!(name, "Flat");
        assert!(!replaced);
        assert!(dest.join("level.dat").is_file());
        assert!(dest.join("db").join("CURRENT").is_file());

        let nested = root.join("nested.mcworld");
        make_mcworld(&nested, true);
        let (name, dest, _) = import_world_archive(&nested, &worlds, "Nested", "ask").unwrap();
        assert_eq!(name, "Nested");
        assert!(dest.join("level.dat").is_file());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn handles_conflict_modes() {
        let root = temp_dir("conflict");
        let worlds = root.join("worlds");
        make_world(&worlds.join("Existing"));

        let archive = root.join("x.mcworld");
        make_mcworld(&archive, false);

        let err = import_world_archive(&archive, &worlds, "Existing", "ask").unwrap_err();
        assert!(err.to_string().contains("ya existe"));

        let (name, _, replaced) =
            import_world_archive(&archive, &worlds, "Existing", "rename").unwrap();
        assert_eq!(name, "Existing (2)");
        assert!(!replaced);
        assert!(worlds.join("Existing (2)").join("level.dat").is_file());

        let (name, _, replaced) =
            import_world_archive(&archive, &worlds, "Existing", "replace").unwrap();
        assert_eq!(name, "Existing");
        assert!(replaced);
        assert!(worlds.join("Existing").join("level.dat").is_file());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_archive_without_level_dat() {
        use zip::write::FileOptions;
        let root = temp_dir("bad");
        let archive = root.join("bad.mcworld");
        let file = std::fs::File::create(&archive).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("readme.txt", FileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, b"nothing").unwrap();
        zip.finish().unwrap();

        let worlds = root.join("worlds");
        let err = import_world_archive(&archive, &worlds, "Bad", "ask").unwrap_err();
        assert!(err.to_string().contains("level.dat"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn update_level_name_preserves_other_properties() {
        let root = temp_dir("props");
        std::fs::write(
            root.join("server.properties"),
            "server-port=19132\nlevel-name=Old\nmax-players=10\n",
        )
        .unwrap();

        update_level_name(&root, "New World").unwrap();
        let text = std::fs::read_to_string(root.join("server.properties")).unwrap();
        assert!(text.contains("level-name=New World"));
        assert!(!text.contains("level-name=Old"));
        assert!(text.contains("server-port=19132"));
        assert!(text.contains("max-players=10"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn classifies_real_save_query_messages() {
        assert_eq!(
            classify_save_query_line("Data saved. Files are now ready to be copied."),
            Some(true)
        );
        assert_eq!(
            classify_save_query_line("A previous save is still in progress."),
            Some(false)
        );
        assert_eq!(classify_save_query_line("Something else"), None);
    }

    #[test]
    fn direct_backup_and_restore_roundtrip() {
        let root = temp_dir("restore");
        let world = root.join("world");
        make_world(&world);
        let backup = root.join("backup");
        copy_dir_all(&world, &backup).unwrap();
        validate_world_dir(&backup).unwrap();

        std::fs::write(world.join("db").join("CURRENT"), b"modified").unwrap();
        std::fs::remove_dir_all(&world).unwrap();
        copy_dir_all(&backup, &world).unwrap();
        validate_world_dir(&world).unwrap();
        assert_eq!(
            std::fs::read(world.join("db").join("CURRENT")).unwrap(),
            b"ok"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn save_query_response_is_not_lost_when_followed_by_file_summary() {
        let state = ServerProcessState::default();
        {
            let mut lines = state.last_lines.lock().unwrap();
            lines.push_back("[INFO] Data saved. Files are now ready to be copied.".to_string());
            lines.push_back("world/db/CURRENT:16".to_string());
        }
        state.output_seq.store(2, Ordering::SeqCst);

        assert_eq!(
            wait_for_save_state(&state, 0, Duration::from_secs(1)).await,
            Some(true)
        );
    }
}
