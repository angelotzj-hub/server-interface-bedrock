use crate::database::{add_console_log, clear_console_logs};
use crate::models::ConsoleLog;
use crate::server::ServerProcessState;
use anyhow::Result;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn get_console_logs(
    app_handle: AppHandle,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<ConsoleLog>, String> {
    let limit = limit.unwrap_or(100);
    let offset = offset.unwrap_or(0);
    crate::database::get_console_logs(&app_handle, limit, offset).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_command(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    command: String,
) -> Result<bool, String> {
    // Never allow command injection through newlines.
    let command = command.trim();
    if command.is_empty() {
        return Err("Comando vacío".to_string());
    }
    if command.contains('\n') || command.contains('\r') {
        return Err("El comando no puede contener saltos de línea".to_string());
    }

    let pid = *state.pid.lock().unwrap();
    if pid
        .map(crate::server::is_process_running_sysinfo)
        .unwrap_or(false)
        == false
    {
        return Err("El servidor no está en ejecución".to_string());
    }

    {
        use tokio::io::AsyncWriteExt;
        let mut guard = state.stdin.lock().await;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| "El stdin del servidor no está disponible".to_string())?;
        let cmd_with_newline = format!("{}\n", command);
        stdin
            .write_all(cmd_with_newline.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
    }

    let log = ConsoleLog {
        id: 0,
        timestamp: chrono::Utc::now().to_rfc3339(),
        level: "command".to_string(),
        source: "server".to_string(),
        message: format!("> {}", command),
        raw_line: Some(command.to_string()),
    };

    let _ = add_console_log(&app_handle, &log);
    let _ = app_handle.emit("console-log", log);

    Ok(true)
}

#[tauri::command]
pub async fn clear_console(app_handle: AppHandle) -> Result<bool, String> {
    clear_console_logs(&app_handle).map_err(|e| e.to_string())?;

    let _ = app_handle.emit("console-cleared", ());

    Ok(true)
}

#[tauri::command]
pub async fn search_console_logs(
    app_handle: AppHandle,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<ConsoleLog>, String> {
    let limit = limit.unwrap_or(100);
    let conn = crate::database::get_db_connection(&app_handle).map_err(|e| e.to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT id, timestamp, level, source, message, raw_line FROM console_logs 
         WHERE message LIKE ?1 OR raw_line LIKE ?1 
         ORDER BY timestamp DESC LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;

    let search_pattern = format!("%{}%", query);
    let logs = stmt
        .query_map(rusqlite::params![search_pattern, limit as i64], |row| {
            Ok(ConsoleLog {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                level: row.get(2)?,
                source: row.get(3)?,
                message: row.get(4)?,
                raw_line: row.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;

    Ok(logs.filter_map(Result::ok).collect())
}

#[tauri::command]
pub async fn get_console_stats(app_handle: AppHandle) -> Result<ConsoleStats, String> {
    let conn = crate::database::get_db_connection(&app_handle).map_err(|e| e.to_string())?;

    let total: i64 = conn
        .query_row("SELECT COUNT(*) FROM console_logs", [], |row| row.get(0))
        .unwrap_or(0);
    let errors: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM console_logs WHERE level = 'error'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let warnings: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM console_logs WHERE level = 'warn'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let commands: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM console_logs WHERE level = 'command'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    let server_logs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM console_logs WHERE source = 'server'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let playit_logs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM console_logs WHERE source = 'playit'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let system_logs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM console_logs WHERE source = 'system'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    Ok(ConsoleStats {
        total_logs: total as usize,
        error_count: errors as usize,
        warning_count: warnings as usize,
        command_count: commands as usize,
        server_logs: server_logs as usize,
        playit_logs: playit_logs as usize,
        system_logs: system_logs as usize,
    })
}

#[derive(serde::Serialize)]
pub struct ConsoleStats {
    pub total_logs: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub command_count: usize,
    pub server_logs: usize,
    pub playit_logs: usize,
    pub system_logs: usize,
}
