use crate::database::{add_backup, get_server_config};
use crate::models::BackupInfo;
use crate::server::{find_existing_server_process, resolve_executable};
use crate::utils::get_backups_dir;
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

    let backup_dir = get_backups_dir().join("config");
    std::fs::create_dir_all(&backup_dir).map_err(|error| {
        format!(
            "No se pudo crear el directorio de backups {}: {error}",
            backup_dir.display()
        )
    })?;
    let backup_path = backup_dir.join(format!("server.properties.{}.bak", Uuid::new_v4().simple()));
    let source_size = std::fs::metadata(&properties_path)
        .map_err(|error| format!("No se pudo consultar server.properties: {error}"))?
        .len();
    let copied_size = std::fs::copy(&properties_path, &backup_path).map_err(|error| {
        format!("No se pudo crear el backup previo de server.properties: {error}")
    })?;
    if copied_size != source_size {
        return Err(format!(
            "El backup previo quedó incompleto en {}; no se modificó server.properties",
            backup_path.display()
        ));
    }

    let original = std::fs::read_to_string(&backup_path).map_err(|error| {
        format!(
            "El backup se creó en {}, pero no se pudo leer: {error}",
            backup_path.display()
        )
    })?;
    let previous_settings = read_performance_settings(&original).map_err(|error| {
        format!(
            "El backup se creó en {}, pero no se pudo validar la configuración actual: {error}",
            backup_path.display()
        )
    })?;
    let backup_size = std::fs::metadata(&backup_path)
        .map_err(|error| format!("No se pudo verificar el backup: {error}"))?
        .len();

    let backup = BackupInfo {
        id: Uuid::new_v4().to_string(),
        name: format!(
            "server.properties antes de ajustes de rendimiento {}",
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S")
        ),
        backup_type: "config".to_string(),
        source_path: properties_path.to_string_lossy().to_string(),
        backup_path: backup_path.to_string_lossy().to_string(),
        size_bytes: backup_size,
        status: "completed".to_string(),
        metadata: serde_json::json!({
            "purpose": "performance_settings_before_save",
            "settings_before": previous_settings,
            "settings_after": settings.clone(),
        }),
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    add_backup(&app_handle, &backup).map_err(|error| {
        format!(
            "El backup existe en {}, pero no se pudo registrar; no se modificó server.properties: {error}",
            backup_path.display()
        )
    })?;

    let updates = [
        ("view-distance", view_distance.to_string()),
        ("tick-distance", tick_distance.to_string()),
        ("max-threads", max_threads.to_string()),
    ];
    let updated = update_properties_content(&original, &updates);
    let temporary_path = properties_path
        .with_file_name(format!("server.properties.{}.tmp", Uuid::new_v4().simple()));
    std::fs::write(&temporary_path, updated.as_bytes()).map_err(|error| {
        format!(
            "El backup está guardado en {}, pero no se pudo preparar el archivo nuevo: {error}",
            backup_path.display()
        )
    })?;
    std::fs::rename(&temporary_path, &properties_path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary_path);
        format!(
            "El backup está guardado en {}, pero no se pudo reemplazar server.properties: {error}",
            backup_path.display()
        )
    })?;

    Ok(PerformanceSettingsSaveResult {
        settings,
        backup_path: backup_path.to_string_lossy().to_string(),
    })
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
