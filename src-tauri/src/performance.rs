use crate::database::{add_backup, get_server_config};
use crate::models::BackupInfo;
use crate::server::{find_existing_server_process, resolve_executable};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, State};
use uuid::Uuid;

const VIEW_DISTANCE_DEFAULT: &str = "32";
const TICK_DISTANCE_DEFAULT: &str = "4";
const MAX_THREADS_DEFAULT: &str = "8";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PerformanceSettings {
    pub view_distance: String,
    pub tick_distance: String,
    pub max_threads: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PerformanceMetrics {
    pub pid: Option<u32>,
    pub cpu_usage_percent: Option<f32>,
    pub memory_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PerformanceSettingsSaveResult {
    pub settings: PerformanceSettings,
    pub backup_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PropertyDiff {
    pub key: String,
    pub current: Option<String>,
    pub proposed: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PropertyChangeResult {
    pub backup_path: String,
    pub changed_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertiesVersion {
    pub id: String,
    pub created_at: String,
    pub reason: String,
    pub backup_path: String,
    pub content: String,
}

#[derive(Default)]
pub struct PerformanceMonitorState {
    system: Mutex<Option<System>>,
}

impl PerformanceMonitorState {
    fn with_system<T>(&self, callback: impl FnOnce(&mut System) -> T) -> Result<T, String> {
        let mut system = self
            .system
            .lock()
            .map_err(|_| "No se pudo acceder al monitor de rendimiento".to_string())?;
        let system = system.get_or_insert_with(System::new);
        Ok(callback(system))
    }
}

#[tauri::command]
pub fn get_performance_settings(app_handle: AppHandle) -> Result<PerformanceSettings, String> {
    let server_dir = configured_server_dir(&app_handle)?;
    let properties_path = server_dir.join("server.properties");
    let contents = std::fs::read_to_string(&properties_path)
        .map_err(|error| format!("No se pudo leer {}: {error}", properties_path.display()))?;
    read_performance_settings(&contents)
}

#[tauri::command]
pub fn save_performance_settings(
    app_handle: AppHandle,
    settings: PerformanceSettings,
) -> Result<PerformanceSettingsSaveResult, String> {
    let (view_distance, tick_distance, max_threads) = validate_settings(&settings)?;
    let config = get_server_config(&app_handle)
        .map_err(|error| format!("No se pudo leer la configuración: {error}"))?;
    if config.readonly_mode {
        return Err(
            "El modo de solo lectura está activado; no se modificó server.properties".into(),
        );
    }

    let server_dir = configured_server_dir(&app_handle)?;
    let properties_path = server_dir.join("server.properties");
    if !properties_path.is_file() {
        return Err(format!(
            "No existe el archivo {}",
            properties_path.display()
        ));
    }

    let original_source = std::fs::read_to_string(&properties_path)
        .map_err(|error| format!("No se pudo leer server.properties: {error}"))?;
    let backup_path = create_properties_backup(
        &app_handle,
        &properties_path,
        &original_source,
        "performance_settings_before_save",
        serde_json::json!({
            "settings_before": read_performance_settings(&original_source)?,
            "settings_after": settings.clone(),
        }),
    )?;
    let original = std::fs::read_to_string(&backup_path).map_err(|error| {
        format!(
            "El backup se creó en {}, pero no se pudo leer: {error}",
            backup_path.display()
        )
    })?;
    if original != original_source {
        return Err(format!(
            "El backup previo no coincide con server.properties en {}; no se modificó el archivo",
            backup_path.display()
        ));
    }
    let updates = [
        ("view-distance", view_distance.to_string()),
        ("tick-distance", tick_distance.to_string()),
        ("max-threads", max_threads.to_string()),
    ];
    let updated = update_properties_content(&original, &updates);
    write_properties_atomically(&properties_path, &updated, &backup_path)?;
    record_properties_version(
        &app_handle,
        &properties_path,
        &updated,
        "performance_settings_saved",
        &backup_path,
    )?;
    crate::activity::record_activity_after_action(
        &app_handle,
        "server_properties_saved",
        &backup_path.to_string_lossy(),
    );
    Ok(PerformanceSettingsSaveResult {
        settings,
        backup_path: backup_path.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub fn preview_property_preset(
    app_handle: AppHandle,
    preset: String,
) -> Result<Vec<PropertyDiff>, String> {
    let path = configured_server_dir(&app_handle)?.join("server.properties");
    let contents = std::fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let current = parse_properties(&contents);
    let updates = preset_updates(&preset)?;
    Ok(updates
        .into_iter()
        .filter_map(|(key, proposed)| {
            let old = current.get(key).cloned();
            (old.as_deref() != Some(proposed.as_str())).then_some(PropertyDiff {
                key: key.to_string(),
                current: old,
                proposed,
            })
        })
        .collect())
}

#[tauri::command]
pub fn apply_property_preset(
    app_handle: AppHandle,
    preset: String,
) -> Result<PropertyChangeResult, String> {
    let config = get_server_config(&app_handle).map_err(|error| error.to_string())?;
    if config.readonly_mode {
        return Err(
            "El modo de solo lectura está activado; no se modificó server.properties".into(),
        );
    }
    let path = configured_server_dir(&app_handle)?.join("server.properties");
    let original = std::fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let updates = preset_updates(&preset)?;
    let diff = property_diff(&original, &updates);
    if diff.is_empty() {
        return Err("El preset no cambia ninguna propiedad".to_string());
    }
    let backup_path = create_properties_backup(
        &app_handle,
        &path,
        &original,
        &format!("preset_{preset}"),
        serde_json::json!({"preset": preset}),
    )?;
    let updated = update_properties_content(&original, &updates);
    write_properties_atomically(&path, &updated, &backup_path)?;
    record_properties_version(
        &app_handle,
        &path,
        &updated,
        &format!("preset_{preset}"),
        &backup_path,
    )?;
    crate::activity::record_activity_after_action(
        &app_handle,
        "server_properties_preset",
        &format!("{preset}; backup={}", backup_path.display()),
    );
    Ok(PropertyChangeResult {
        backup_path: backup_path.to_string_lossy().to_string(),
        changed_keys: diff.into_iter().map(|change| change.key).collect(),
    })
}

#[tauri::command]
pub fn get_properties_history(
    app_handle: AppHandle,
    limit: Option<usize>,
) -> Result<Vec<PropertiesVersion>, String> {
    let limit = limit.unwrap_or(50).clamp(1, 200);
    let conn =
        crate::database::get_db_connection(&app_handle).map_err(|error| error.to_string())?;
    let mut statement = conn
        .prepare(
            "SELECT id, created_at, reason, backup_path, content
             FROM properties_history ORDER BY created_at DESC LIMIT ?1",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([limit as i64], |row| {
            Ok(PropertiesVersion {
                id: row.get(0)?,
                created_at: row.get(1)?,
                reason: row.get(2)?,
                backup_path: row.get(3)?,
                content: row.get(4)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn revert_properties_version(
    app_handle: AppHandle,
    version_id: String,
) -> Result<String, String> {
    let config = get_server_config(&app_handle).map_err(|error| error.to_string())?;
    if config.readonly_mode {
        return Err(
            "El modo de solo lectura está activado; no se modificó server.properties".into(),
        );
    }
    let path = configured_server_dir(&app_handle)?.join("server.properties");
    let conn =
        crate::database::get_db_connection(&app_handle).map_err(|error| error.to_string())?;
    let (version_path, content): (String, String) = conn
        .query_row(
            "SELECT file_path, content FROM properties_history WHERE id = ?1",
            [&version_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|error| format!("No se encontró la versión solicitada: {error}"))?;
    let stored_path = PathBuf::from(version_path)
        .canonicalize()
        .map_err(|error| format!("La ruta de la versión ya no es accesible: {error}"))?;
    let current_path = path
        .canonicalize()
        .map_err(|error| format!("No se pudo validar server.properties: {error}"))?;
    if stored_path != current_path {
        return Err("La versión pertenece a otra ruta de servidor".to_string());
    }
    let original = std::fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer server.properties: {error}"))?;
    if original == content {
        return Err("server.properties ya coincide con esta versión".to_string());
    }
    let backup_path = create_properties_backup(
        &app_handle,
        &path,
        &original,
        "before_history_revert",
        serde_json::json!({"reverted_version": version_id}),
    )?;
    write_properties_atomically(&path, &content, &backup_path)?;
    record_properties_version(
        &app_handle,
        &path,
        &content,
        &format!("reverted_to_{version_id}"),
        &backup_path,
    )?;
    crate::activity::record_activity_after_action(
        &app_handle,
        "server_properties_reverted",
        &format!("versión={version_id}; backup={}", backup_path.display()),
    );
    Ok(backup_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn compare_properties_version(
    app_handle: AppHandle,
    version_id: String,
) -> Result<Vec<PropertyDiff>, String> {
    let path = configured_server_dir(&app_handle)?.join("server.properties");
    let current_contents = std::fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer server.properties: {error}"))?;
    let conn =
        crate::database::get_db_connection(&app_handle).map_err(|error| error.to_string())?;
    let version_contents: String = conn
        .query_row(
            "SELECT content FROM properties_history WHERE id = ?1",
            [&version_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("No se encontró la versión solicitada: {error}"))?;
    let current = parse_properties(&current_contents);
    let version = parse_properties(&version_contents);
    let keys = current.keys().chain(version.keys()).collect::<HashSet<_>>();
    Ok(keys
        .into_iter()
        .filter_map(|key| {
            let current_value = current.get(key).cloned();
            let version_value = version.get(key).cloned();
            (current_value != version_value).then_some(PropertyDiff {
                key: key.clone(),
                current: current_value,
                proposed: version_value.unwrap_or_default(),
            })
        })
        .collect())
}

fn create_properties_backup(
    app_handle: &AppHandle,
    properties_path: &std::path::Path,
    original: &str,
    reason: &str,
    details: serde_json::Value,
) -> Result<PathBuf, String> {
    let backup_dir = crate::backups::backup_root_for(app_handle)?.join("config");
    std::fs::create_dir_all(&backup_dir).map_err(|error| {
        format!(
            "No se pudo crear el directorio de backups {}: {error}",
            backup_dir.display()
        )
    })?;
    let backup_path = backup_dir.join(format!("server.properties.{}.bak", Uuid::new_v4().simple()));
    std::fs::write(&backup_path, original.as_bytes()).map_err(|error| {
        format!("No se pudo crear el backup previo de server.properties: {error}")
    })?;
    let verified = std::fs::read_to_string(&backup_path).map_err(|error| {
        format!(
            "El backup previo existe en {}, pero no se pudo leer: {error}",
            backup_path.display()
        )
    })?;
    if verified != original {
        return Err(format!(
            "El backup previo no coincide con server.properties en {}; no se modificó el archivo",
            backup_path.display()
        ));
    }

    let backup = BackupInfo {
        id: Uuid::new_v4().to_string(),
        name: format!(
            "server.properties {} {}",
            reason,
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S")
        ),
        backup_type: "config".to_string(),
        source_path: properties_path.to_string_lossy().to_string(),
        backup_path: backup_path.to_string_lossy().to_string(),
        size_bytes: original.len() as u64,
        status: "completed".to_string(),
        metadata: serde_json::json!({
            "purpose": reason,
            "details": details,
        }),
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    add_backup(app_handle, &backup).map_err(|error| {
        format!(
            "El backup existe en {}, pero no se pudo registrar; no se modificó server.properties: {error}",
            backup_path.display()
        )
    })?;
    record_properties_version(
        app_handle,
        properties_path,
        original,
        &format!("{reason}:antes"),
        &backup_path,
    )?;
    Ok(backup_path)
}

fn write_properties_atomically(
    properties_path: &std::path::Path,
    contents: &str,
    backup_path: &std::path::Path,
) -> Result<(), String> {
    let temporary_path = properties_path
        .with_file_name(format!("server.properties.{}.tmp", Uuid::new_v4().simple()));
    std::fs::write(&temporary_path, contents.as_bytes()).map_err(|error| {
        format!(
            "El backup está guardado en {}, pero no se pudo preparar el archivo nuevo: {error}",
            backup_path.display()
        )
    })?;
    let file = std::fs::File::open(&temporary_path)
        .map_err(|error| format!("No se pudo verificar el archivo temporal: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("No se pudo sincronizar el archivo temporal: {error}"))?;
    std::fs::rename(&temporary_path, properties_path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary_path);
        format!(
            "El backup está guardado en {}, pero no se pudo reemplazar server.properties: {error}",
            backup_path.display()
        )
    })
}

fn record_properties_version(
    app_handle: &AppHandle,
    properties_path: &std::path::Path,
    content: &str,
    reason: &str,
    backup_path: &std::path::Path,
) -> Result<(), String> {
    let conn = crate::database::get_db_connection(app_handle).map_err(|error| error.to_string())?;
    conn.execute(
        "INSERT INTO properties_history (id, file_path, content, reason, backup_path, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            properties_path.to_string_lossy(),
            content,
            reason,
            backup_path.to_string_lossy(),
            chrono::Utc::now().to_rfc3339(),
        ],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

fn preset_updates(preset: &str) -> Result<Vec<(&'static str, String)>, String> {
    let values: &[(&str, &str)] = match preset {
        "survival" => &[
            ("gamemode", "survival"),
            ("difficulty", "normal"),
            ("allow-cheats", "false"),
        ],
        "creative" => &[
            ("gamemode", "creative"),
            ("difficulty", "normal"),
            ("allow-cheats", "true"),
        ],
        "performance" => &[
            ("view-distance", "10"),
            ("tick-distance", "4"),
            ("max-threads", "8"),
        ],
        "friends" => &[
            ("allow-list", "false"),
            ("max-players", "10"),
            ("online-mode", "true"),
        ],
        _ => return Err(format!("Preset desconocido: {preset}")),
    };
    Ok(values
        .iter()
        .map(|(key, value)| (*key, (*value).to_string()))
        .collect())
}

fn parse_properties(contents: &str) -> HashMap<String, String> {
    contents
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
                return None;
            }
            let (key, value) = trimmed.split_once('=')?;
            Some((key.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

fn property_diff(contents: &str, updates: &[(&str, String)]) -> Vec<PropertyDiff> {
    let current = parse_properties(contents);
    updates
        .iter()
        .filter_map(|(key, proposed)| {
            let old = current.get(*key).cloned();
            (old.as_deref() != Some(proposed.as_str())).then_some(PropertyDiff {
                key: (*key).to_string(),
                current: old,
                proposed: proposed.clone(),
            })
        })
        .collect()
}

#[tauri::command]
pub fn get_server_process_metrics(
    app_handle: AppHandle,
    monitor: State<'_, PerformanceMonitorState>,
) -> Result<PerformanceMetrics, String> {
    let server_dir = configured_server_dir(&app_handle)?;
    let config = get_server_config(&app_handle)
        .map_err(|error| format!("No se pudo leer la configuración: {error}"))?;
    let executable = resolve_executable(&server_dir, &config.server_executable);
    let Some(pid) = find_existing_server_process(&server_dir, &executable) else {
        return Ok(PerformanceMetrics {
            pid: None,
            cpu_usage_percent: None,
            memory_bytes: None,
        });
    };

    let metrics = monitor.with_system(|system| {
        let process_pid = Pid::from_u32(pid);
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[process_pid]),
            true,
            ProcessRefreshKind::new().with_cpu().with_memory(),
        );
        system
            .process(process_pid)
            .map(|process| PerformanceMetrics {
                pid: Some(pid),
                cpu_usage_percent: Some(process.cpu_usage()),
                memory_bytes: Some(process.memory()),
            })
    })?;

    Ok(metrics.unwrap_or(PerformanceMetrics {
        pid: None,
        cpu_usage_percent: None,
        memory_bytes: None,
    }))
}

fn configured_server_dir(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let config = get_server_config(app_handle)
        .map_err(|error| format!("No se pudo leer la configuración: {error}"))?;
    if config.server_path.trim().is_empty() {
        return Err("Configura la carpeta del servidor antes de usar Rendimiento".into());
    }

    let server_dir = PathBuf::from(config.server_path);
    if !server_dir.is_dir() {
        return Err(format!(
            "La carpeta configurada del servidor no existe: {}",
            server_dir.display()
        ));
    }
    Ok(server_dir)
}

fn read_performance_settings(contents: &str) -> Result<PerformanceSettings, String> {
    let properties = contents
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            Some((key.trim().to_string(), value.trim().to_string()))
        })
        .collect::<HashMap<_, _>>();

    Ok(PerformanceSettings {
        view_distance: properties
            .get("view-distance")
            .cloned()
            .unwrap_or_else(|| VIEW_DISTANCE_DEFAULT.to_string()),
        tick_distance: properties
            .get("tick-distance")
            .cloned()
            .unwrap_or_else(|| TICK_DISTANCE_DEFAULT.to_string()),
        max_threads: properties
            .get("max-threads")
            .cloned()
            .unwrap_or_else(|| MAX_THREADS_DEFAULT.to_string()),
    })
}

fn validate_settings(settings: &PerformanceSettings) -> Result<(u32, u32, u32), String> {
    let view_distance = parse_setting("view-distance", &settings.view_distance, 5, 32)?;
    let tick_distance = parse_setting("tick-distance", &settings.tick_distance, 4, 12)?;
    let max_threads = parse_setting("max-threads", &settings.max_threads, 0, 256)?;
    Ok((view_distance, tick_distance, max_threads))
}

fn parse_setting(key: &str, value: &str, min: u32, max: u32) -> Result<u32, String> {
    let parsed = value
        .trim()
        .parse::<u32>()
        .map_err(|_| format!("{key} debe ser un número entero entre {min} y {max}"))?;
    if !(min..=max).contains(&parsed) {
        return Err(format!("{key} debe estar entre {min} y {max}"));
    }
    Ok(parsed)
}

fn update_properties_content(contents: &str, updates: &[(&str, String)]) -> String {
    let newline = if contents.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let ends_with_newline = contents.ends_with('\n');
    let mut found = HashSet::new();
    let mut lines = contents
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
                return line.to_string();
            }

            let Some((key, _)) = line.split_once('=') else {
                return line.to_string();
            };
            let key = key.trim();
            if let Some((_, value)) = updates.iter().find(|(updated_key, _)| *updated_key == key) {
                found.insert(key.to_string());
                format!("{key}={value}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>();

    for (key, value) in updates {
        if !found.contains(*key) {
            lines.push(format!("{key}={value}"));
        }
    }

    let mut updated = lines.join(newline);
    if ends_with_newline && !updated.is_empty() {
        updated.push_str(newline);
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::{
        PerformanceSettings, parse_setting, read_performance_settings, update_properties_content,
        validate_settings,
    };

    #[test]
    fn reads_settings_and_uses_defaults_when_keys_are_missing() {
        let settings = read_performance_settings("# server config\nview-distance=24\n").unwrap();
        assert_eq!(
            settings,
            PerformanceSettings {
                view_distance: "24".into(),
                tick_distance: "4".into(),
                max_threads: "8".into(),
            }
        );
    }

    #[test]
    fn validates_setting_ranges_and_integer_values() {
        assert_eq!(parse_setting("view-distance", "32", 5, 32).unwrap(), 32);
        assert!(parse_setting("view-distance", "4", 5, 32).is_err());
        assert!(parse_setting("tick-distance", "4.5", 4, 12).is_err());
        assert!(parse_setting("max-threads", "257", 0, 256).is_err());
        assert_eq!(
            validate_settings(&PerformanceSettings {
                view_distance: "16".into(),
                tick_distance: "6".into(),
                max_threads: "0".into(),
            })
            .unwrap(),
            (16, 6, 0)
        );
    }

    #[test]
    fn updates_only_target_properties_and_preserves_comments_and_line_endings() {
        let original = "# keep this\r\nserver-name=My world\r\nview-distance=32\r\n";
        let updated = update_properties_content(
            original,
            &[
                ("view-distance", "20".into()),
                ("tick-distance", "8".into()),
                ("max-threads", "4".into()),
            ],
        );

        assert_eq!(
            updated,
            "# keep this\r\nserver-name=My world\r\nview-distance=20\r\ntick-distance=8\r\nmax-threads=4\r\n"
        );
    }
}
