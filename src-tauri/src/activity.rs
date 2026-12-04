use rusqlite::params;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
pub struct ActivityEntry {
    pub id: i64,
    pub actor: String,
    pub action: String,
    pub result: String,
    pub detail: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerHours {
    pub name: String,
    pub xuid: Option<String>,
    pub seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailyActivity {
    pub day: String,
    pub events: u32,
    pub backups: u32,
    pub crashes: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerStatistics {
    pub uptime_seconds: u64,
    pub peak_players: u32,
    pub backups: u32,
    pub crashes: u32,
    pub players: Vec<PlayerHours>,
    pub daily: Vec<DailyActivity>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CrashReportSummary {
    pub path: String,
    pub occurred_at: String,
    pub exit_code: i32,
    pub process_metrics: Option<ProcessMetricsSnapshot>,
    pub last_lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessMetricsSnapshot {
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

pub fn capture_process_snapshot(pid: u32) -> Option<ProcessMetricsSnapshot> {
    static SYSTEM: OnceLock<Mutex<System>> = OnceLock::new();
    let mut system = SYSTEM
        .get_or_init(|| Mutex::new(System::new()))
        .lock()
        .ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[Pid::from_u32(pid)]),
        true,
        ProcessRefreshKind::new().with_cpu().with_memory(),
    );
    system
        .process(Pid::from_u32(pid))
        .map(|process| ProcessMetricsSnapshot {
            cpu_percent: process.cpu_usage(),
            memory_bytes: process.memory(),
        })
}

pub fn record_activity(
    app: &AppHandle,
    actor: &str,
    action: &str,
    result: &str,
    detail: &str,
) -> Result<(), String> {
    let connection = crate::database::get_db_connection(app).map_err(|error| error.to_string())?;
    connection
        .execute(
            "INSERT INTO activity_log (actor, action, result, detail) VALUES (?1, ?2, ?3, ?4)",
            params![actor, action, result, detail],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn record_activity_after_action(app: &AppHandle, action: &str, detail: &str) {
    record_activity_notice(app, "app", action, detail);
}

fn record_activity_notice(app: &AppHandle, actor: &str, action: &str, detail: &str) {
    if let Err(error) = record_activity(app, actor, action, "success", detail) {
        log::error!("No se pudo registrar la actividad {action}: {error}");
        let _ = app.emit(
            "activity-log-error",
            format!("La acción se completó, pero falló su registro de auditoría: {error}"),
        );
    }
}

pub fn record_server_started(app: &AppHandle, pid: u32) -> Result<(), String> {
    let connection = crate::database::get_db_connection(app).map_err(|error| error.to_string())?;
    connection
        .execute(
            "INSERT INTO server_sessions (pid) VALUES (?1)",
            params![pid],
        )
        .map_err(|error| error.to_string())?;
    record_activity(app, "app", "server_start", "success", &format!("PID {pid}"))
}

pub fn record_server_exited(
    app: &AppHandle,
    pid: u32,
    exit_code: i32,
    stopped_by_user: bool,
    lines: &[String],
    process_metrics: Option<ProcessMetricsSnapshot>,
) -> Result<(), String> {
    let connection = crate::database::get_db_connection(app).map_err(|error| error.to_string())?;
    connection
        .execute(
            "UPDATE server_sessions SET ended_at = datetime('now'), exit_code = ?1
             WHERE id = (SELECT id FROM server_sessions WHERE ended_at IS NULL ORDER BY id DESC LIMIT 1)",
            params![exit_code],
        )
        .map_err(|error| error.to_string())?;
    connection
        .execute(
            "UPDATE player_sessions SET ended_at = datetime('now') WHERE ended_at IS NULL",
            [],
        )
        .map_err(|error| error.to_string())?;
    let action = if stopped_by_user || exit_code == 0 {
        "server_stop"
    } else {
        "server_crash"
    };
    let result = if stopped_by_user || exit_code == 0 {
        "success"
    } else {
        "failure"
    };
    record_activity_after_action(
        app,
        action,
        &format!("resultado={result}; PID {pid}; código de salida {exit_code}"),
    );

    if !stopped_by_user && exit_code != 0 {
        write_crash_report(app, pid, exit_code, lines, process_metrics)?;
    }
    Ok(())
}

fn write_crash_report(
    app: &AppHandle,
    pid: u32,
    exit_code: i32,
    lines: &[String],
    process_metrics: Option<ProcessMetricsSnapshot>,
) -> Result<(), String> {
    let log_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("logs")
        .join("crashes");
    std::fs::create_dir_all(&log_dir).map_err(|error| error.to_string())?;

    let report = serde_json::json!({
        "occurred_at": chrono::Utc::now().to_rfc3339(),
        "pid": pid,
        "exit_code": exit_code,
        "process_metrics": process_metrics,
        "last_lines": lines.iter().rev().take(200).rev().collect::<Vec<_>>(),
    });
    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let path: PathBuf = log_dir.join(format!("crash-{timestamp}-{pid}.json"));
    let serialized = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
    std::fs::write(path, serialized).map_err(|error| error.to_string())
}

pub fn record_player_log_line(app: &AppHandle, line: &str) -> Result<(), String> {
    let connection = crate::database::get_db_connection(app).map_err(|error| error.to_string())?;
    if let Some((connected, rest)) = line
        .split_once("Player connected: ")
        .map(|(_, rest)| (true, rest))
        .or_else(|| {
            line.split_once("Player disconnected: ")
                .map(|(_, rest)| (false, rest))
        })
    {
        let fields = rest.split(',').map(str::trim).collect::<Vec<_>>();
        let name = fields.first().copied().unwrap_or_default();
        if !name.is_empty() {
            let xuid = fields
                .iter()
                .find_map(|field| {
                    let (key, value) = field.split_once(':')?;
                    key.trim()
                        .eq_ignore_ascii_case("xuid")
                        .then(|| value.trim())
                })
                .filter(|value| !value.is_empty());
            if connected {
                connection
                    .execute(
                        "UPDATE player_sessions SET ended_at = datetime('now')
                         WHERE ended_at IS NULL AND (xuid = ?1 OR (?1 IS NULL AND name = ?2))",
                        params![xuid, name],
                    )
                    .map_err(|error| error.to_string())?;
                connection
                    .execute(
                        "INSERT INTO player_sessions (name, xuid) VALUES (?1, ?2)",
                        params![name, xuid],
                    )
                    .map_err(|error| error.to_string())?;
            } else {
                connection
                    .execute(
                        "UPDATE player_sessions SET ended_at = datetime('now')
                         WHERE id = (
                           SELECT id FROM player_sessions
                           WHERE ended_at IS NULL AND (xuid = ?1 OR (?1 IS NULL AND name = ?2))
                           ORDER BY id DESC LIMIT 1
                         )",
                        params![xuid, name],
                    )
                    .map_err(|error| error.to_string())?;
            }
            record_activity_notice(
                app,
                name,
                if connected {
                    "player_connected"
                } else {
                    "player_disconnected"
                },
                &format!(
                    "jugador={name}; XUID={}",
                    xuid.unwrap_or("XUID no disponible")
                ),
            );
        }
    }

    if let Some((_, rest)) = line.split_once("players online:") {
        if let Some(count) = rest
            .trim_start()
            .split('/')
            .next()
            .and_then(|value| value.trim().parse::<u32>().ok())
        {
            connection
                .execute(
                    "UPDATE server_statistics SET peak_players = max(peak_players, ?1) WHERE id = 1",
                    params![count],
                )
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn get_activity_log(
    app_handle: AppHandle,
    limit: Option<u32>,
) -> Result<Vec<ActivityEntry>, String> {
    let connection = crate::database::get_db_connection(&app_handle).map_err(|e| e.to_string())?;
    let mut statement = connection
        .prepare(
            "SELECT id, actor, action, result, detail, created_at
             FROM activity_log ORDER BY id DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![limit.unwrap_or(200).clamp(1, 2000)], |row| {
            Ok(ActivityEntry {
                id: row.get(0)?,
                actor: row.get(1)?,
                action: row.get(2)?,
                result: row.get(3)?,
                detail: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_server_statistics(app_handle: AppHandle) -> Result<ServerStatistics, String> {
    let connection = crate::database::get_db_connection(&app_handle).map_err(|e| e.to_string())?;
    let (uptime_seconds, peak_players, backups, crashes) = connection
        .query_row(
            "SELECT
               COALESCE((SELECT SUM(CAST((julianday(COALESCE(ended_at, datetime('now'))) - julianday(started_at)) * 86400 AS INTEGER)) FROM server_sessions), 0),
               (SELECT peak_players FROM server_statistics WHERE id = 1),
               (SELECT COUNT(*) FROM backups WHERE status = 'completed'),
               (SELECT COUNT(*) FROM activity_log WHERE action = 'server_crash')",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?.max(0) as u64,
                    row.get::<_, u32>(1)?,
                    row.get::<_, u32>(2)?,
                    row.get::<_, u32>(3)?,
                ))
            },
        )
        .map_err(|e| e.to_string())?;

    let mut player_statement = connection
        .prepare(
            "SELECT name, xuid,
               SUM(CAST((julianday(COALESCE(ended_at, datetime('now'))) - julianday(started_at)) * 86400 AS INTEGER))
             FROM player_sessions GROUP BY COALESCE(xuid, name), name ORDER BY 3 DESC LIMIT 100",
        )
        .map_err(|e| e.to_string())?;
    let players = player_statement
        .query_map([], |row| {
            Ok(PlayerHours {
                name: row.get(0)?,
                xuid: row.get(1)?,
                seconds: row.get::<_, i64>(2)?.max(0) as u64,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut daily_statement = connection
        .prepare(
            "SELECT date(created_at),
               COUNT(*),
               SUM(CASE WHEN action LIKE 'backup%' THEN 1 ELSE 0 END),
               SUM(CASE WHEN action = 'server_crash' THEN 1 ELSE 0 END)
             FROM activity_log
             WHERE created_at >= datetime('now', '-6 days')
             GROUP BY date(created_at) ORDER BY date(created_at)",
        )
        .map_err(|e| e.to_string())?;
    let daily = daily_statement
        .query_map([], |row| {
            Ok(DailyActivity {
                day: row.get(0)?,
                events: row.get(1)?,
                backups: row.get(2)?,
                crashes: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    Ok(ServerStatistics {
        uptime_seconds,
        peak_players,
        backups,
        crashes,
        players,
        daily,
    })
}

#[tauri::command]
pub fn get_recent_crash_reports(app_handle: AppHandle) -> Result<Vec<CrashReportSummary>, String> {
    let crash_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("logs")
        .join("crashes");
    if !crash_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut paths = std::fs::read_dir(&crash_dir)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect::<Vec<_>>();
    paths.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    paths.reverse();

    paths
        .into_iter()
        .take(20)
        .map(|path| {
            let contents = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
            let value: serde_json::Value =
                serde_json::from_str(&contents).map_err(|error| error.to_string())?;
            Ok(CrashReportSummary {
                path: path.to_string_lossy().to_string(),
                occurred_at: value
                    .get("occurred_at")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                exit_code: value
                    .get("exit_code")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(-1) as i32,
                process_metrics: value
                    .get("process_metrics")
                    .filter(|metrics| !metrics.is_null())
                    .and_then(|metrics| {
                        Some(ProcessMetricsSnapshot {
                            cpu_percent: metrics.get("cpu_percent")?.as_f64()? as f32,
                            memory_bytes: metrics.get("memory_bytes")?.as_u64()?,
                        })
                    }),
                last_lines: value
                    .get("last_lines")
                    .and_then(serde_json::Value::as_array)
                    .map(|lines| {
                        lines
                            .iter()
                            .filter_map(serde_json::Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect()
}
