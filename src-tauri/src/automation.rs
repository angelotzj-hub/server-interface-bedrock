use crate::server::ServerProcessState;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    str::FromStr,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};

const DATABASE_NAME: &str = "server_bedrock_interface.db";
const MAX_INTERVAL_MINUTES: u32 = 525_600;
const MAX_HISTORY: usize = 200;
static SCHEDULER_STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
pub enum AutomationWebhookEvent {
    ServerStarted,
    ServerStopped,
    ServerCrashed { exit_code: Option<i32> },
    PlayerConnected { player_name: String },
    PlayerDisconnected { player_name: String },
    BackupCompleted { backup_name: String },
    Alert { title: String, message: String },
}

impl AutomationWebhookEvent {
    fn content(&self) -> String {
        match self {
            Self::ServerStarted => "Servidor iniciado".to_string(),
            Self::ServerStopped => "Servidor detenido".to_string(),
            Self::ServerCrashed { exit_code } => match exit_code {
                Some(code) => format!("El servidor se cerró inesperadamente (código {code})"),
                None => "El servidor se cerró inesperadamente".to_string(),
            },
            Self::PlayerConnected { player_name } => {
                format!("Jugador conectado: {player_name}")
            }
            Self::PlayerDisconnected { player_name } => {
                format!("Jugador desconectado: {player_name}")
            }
            Self::BackupCompleted { backup_name } => {
                format!("Backup completado: {backup_name}")
            }
            Self::Alert { title, message } => format!("Alerta: {title}\n{message}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomationAction {
    Backup,
    Restart,
    Say,
    Save,
}

impl AutomationAction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Backup => "backup",
            Self::Restart => "restart",
            Self::Say => "say",
            Self::Save => "save",
        }
    }
}

impl FromStr for AutomationAction {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "backup" => Ok(Self::Backup),
            "restart" => Ok(Self::Restart),
            "say" => Ok(Self::Say),
            "save" => Ok(Self::Save),
            _ => Err("Tipo de tarea no válido".to_string()),
        }
    }
}

fn parse_database_action(value: String, column: usize) -> rusqlite::Result<AutomationAction> {
    AutomationAction::from_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, error)),
        )
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationTask {
    pub id: String,
    pub name: String,
    pub action: AutomationAction,
    pub interval_minutes: u32,
    pub enabled: bool,
    pub message: Option<String>,
    pub next_run_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationExecution {
    pub id: String,
    pub task_id: String,
    pub task_name: String,
    pub action: AutomationAction,
    pub status: String,
    pub result: String,
    pub started_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug)]
struct DueTask {
    id: String,
    name: String,
    action: AutomationAction,
    message: Option<String>,
}

fn get_db_path(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let app_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&app_dir).map_err(|error| error.to_string())?;
    Ok(app_dir.join(DATABASE_NAME))
}

fn get_connection(app_handle: &AppHandle) -> Result<Connection, String> {
    let connection =
        Connection::open(get_db_path(app_handle)?).map_err(|error| error.to_string())?;
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS automation_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                webhook_url TEXT
            );
            INSERT OR IGNORE INTO automation_settings (id, webhook_url) VALUES (1, NULL);
            CREATE TABLE IF NOT EXISTS automation_tasks (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                action TEXT NOT NULL,
                interval_minutes INTEGER NOT NULL,
                enabled INTEGER NOT NULL,
                message TEXT,
                next_run_at INTEGER,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS automation_executions (
                id TEXT PRIMARY KEY,
                task_id TEXT NOT NULL,
                task_name TEXT NOT NULL,
                action TEXT NOT NULL,
                status TEXT NOT NULL,
                result TEXT NOT NULL,
                started_at TEXT NOT NULL,
                completed_at TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_automation_executions_started
                ON automation_executions(started_at DESC);",
        )
        .map_err(|error| error.to_string())?;
    Ok(connection)
}

fn report_automation_error(app_handle: &AppHandle, error: &str) {
    log::error!("Error del programador de tareas: {error}");
    let _ = app_handle.emit("automation-task-error", error.to_string());
}

fn get_saved_webhook(app_handle: &AppHandle) -> Result<String, String> {
    let connection = get_connection(app_handle)?;
    let webhook_url: Option<String> = connection
        .query_row(
            "SELECT webhook_url FROM automation_settings WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    webhook_url
        .filter(|url| !url.is_empty())
        .ok_or_else(|| "No hay un webhook de Discord configurado".to_string())
}

async fn post_webhook_message(webhook_url: String, content: String) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| "No se pudo preparar la solicitud al webhook".to_string())?;
    let response = client
        .post(webhook_url)
        .json(&serde_json::json!({
            "content": content,
            "allowed_mentions": { "parse": [] }
        }))
        .send()
        .await
        .map_err(|error| format!("No se pudo contactar el webhook: {}", error.without_url()))?;

    if !response.status().is_success() {
        return Err(format!(
            "Discord respondió con HTTP {}",
            response.status().as_u16()
        ));
    }
    Ok(())
}

/// Sends one configured notification asynchronously. Errors never include the secret URL.
pub async fn send_automation_webhook_event(
    app_handle: &AppHandle,
    event: AutomationWebhookEvent,
) -> Result<(), String> {
    let webhook_url = get_saved_webhook(app_handle)?;
    let content: String = event.content().chars().take(1_900).collect();
    post_webhook_message(webhook_url, content).await
}

/// Schedules a notification without holding up server/world/backup event handlers.
pub fn dispatch_automation_webhook_event(app_handle: AppHandle, event: AutomationWebhookEvent) {
    tauri::async_runtime::spawn(async move {
        if let Err(error) = send_automation_webhook_event(&app_handle, event).await {
            log::error!("No se pudo enviar el webhook de automatización: {error}");
            let _ = app_handle.emit("automation-webhook-error", error);
        }
    });
}

fn validate_task(
    name: &str,
    action: AutomationAction,
    interval_minutes: u32,
    message: Option<&str>,
) -> Result<(String, Option<String>), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err("El nombre debe tener entre 1 y 80 caracteres".to_string());
    }
    if interval_minutes == 0 || interval_minutes > MAX_INTERVAL_MINUTES {
        return Err(format!(
            "El intervalo debe estar entre 1 y {MAX_INTERVAL_MINUTES} minutos"
        ));
    }

    let message = match action {
        AutomationAction::Say => {
            let message = message.unwrap_or_default().trim();
            if message.is_empty() || message.chars().count() > 256 {
                return Err("El mensaje de say debe tener entre 1 y 256 caracteres".to_string());
            }
            if message.contains('\n') || message.contains('\r') {
                return Err("El mensaje no puede contener saltos de línea".to_string());
            }
            Some(message.to_string())
        }
        AutomationAction::Backup | AutomationAction::Restart | AutomationAction::Save => {
            if message.is_some_and(|value| !value.trim().is_empty()) {
                return Err("Esta acción no admite un mensaje".to_string());
            }
            None
        }
    };

    Ok((name.to_string(), message))
}

fn validate_webhook_url(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() > 2_048 {
        return Err("La URL del webhook es demasiado larga".to_string());
    }

    let url =
        reqwest::Url::parse(value).map_err(|_| "La URL del webhook no es válida".to_string())?;
    let valid_host = matches!(url.host_str(), Some("discord.com") | Some("discordapp.com"));
    let mut segments = url.path_segments().into_iter().flatten();
    let valid_path = segments.next() == Some("api")
        && segments.next() == Some("webhooks")
        && segments.next().is_some_and(|segment| !segment.is_empty())
        && segments.next().is_some_and(|segment| !segment.is_empty())
        && segments.next().is_none();

    if url.scheme() != "https"
        || !valid_host
        || url.username() != ""
        || url.password().is_some()
        || url.port().is_some_and(|port| port != 443)
        || url.query().is_some()
        || url.fragment().is_some()
        || !valid_path
    {
        return Err("Usa una URL HTTPS válida de webhook de Discord".to_string());
    }

    Ok(value.to_string())
}

#[tauri::command]
pub async fn get_automation_webhook_status(app_handle: AppHandle) -> Result<bool, String> {
    let connection = get_connection(&app_handle)?;
    let value: Option<String> = connection
        .query_row(
            "SELECT webhook_url FROM automation_settings WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    Ok(value.is_some_and(|url| !url.is_empty()))
}

#[tauri::command]
pub async fn save_automation_webhook(
    app_handle: AppHandle,
    webhook_url: String,
) -> Result<bool, String> {
    let validated_url = validate_webhook_url(&webhook_url)?;
    let connection = get_connection(&app_handle)?;
    connection
        .execute(
            "UPDATE automation_settings SET webhook_url = ?1 WHERE id = 1",
            params![if validated_url.is_empty() {
                None
            } else {
                Some(validated_url)
            }],
        )
        .map_err(|error| error.to_string())?;
    Ok(true)
}

#[tauri::command]
pub async fn test_automation_webhook(app_handle: AppHandle) -> Result<String, String> {
    let webhook_url = get_saved_webhook(&app_handle)?;
    post_webhook_message(
        webhook_url,
        "Prueba de webhook desde Server Bedrock Interface.".to_string(),
    )
    .await?;
    Ok("Webhook probado correctamente".to_string())
}

#[tauri::command]
pub async fn list_automation_tasks(app_handle: AppHandle) -> Result<Vec<AutomationTask>, String> {
    let connection = get_connection(&app_handle)?;
    let mut statement = connection
        .prepare(
            "SELECT id, name, action, interval_minutes, enabled, message,
                    CASE WHEN next_run_at IS NULL THEN NULL
                         ELSE datetime(next_run_at, 'unixepoch') END,
                    created_at, updated_at
             FROM automation_tasks ORDER BY created_at DESC",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            let action = parse_database_action(row.get(2)?, 2)?;
            Ok(AutomationTask {
                id: row.get(0)?,
                name: row.get(1)?,
                action,
                interval_minutes: row.get(3)?,
                enabled: row.get(4)?,
                message: row.get(5)?,
                next_run_at: row.get(6)?,
                created_at: row.get(7)?,
                updated_at: row.get(8)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn save_automation_task(
    app_handle: AppHandle,
    id: Option<String>,
    name: String,
    action: AutomationAction,
    interval_minutes: u32,
    enabled: bool,
    message: Option<String>,
) -> Result<AutomationTask, String> {
    let (name, message) = validate_task(&name, action, interval_minutes, message.as_deref())?;
    let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if id.trim().is_empty() || id.len() > 64 {
        return Err("El identificador de tarea no es válido".to_string());
    }

    let connection = get_connection(&app_handle)?;
    let now = chrono::Utc::now().to_rfc3339();
    let next_run_at = if enabled {
        Some(chrono::Utc::now().timestamp() + i64::from(interval_minutes) * 60)
    } else {
        None
    };
    connection
        .execute(
            "INSERT INTO automation_tasks
                (id, name, action, interval_minutes, enabled, message, next_run_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                action = excluded.action,
                interval_minutes = excluded.interval_minutes,
                enabled = excluded.enabled,
                message = excluded.message,
                next_run_at = excluded.next_run_at,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                action.as_str(),
                interval_minutes,
                enabled,
                message,
                next_run_at,
                now
            ],
        )
        .map_err(|error| error.to_string())?;

    list_automation_tasks(app_handle)
        .await?
        .into_iter()
        .find(|task| task.id == id)
        .ok_or_else(|| "No se pudo guardar la tarea".to_string())
}

#[tauri::command]
pub async fn set_automation_task_enabled(
    app_handle: AppHandle,
    task_id: String,
    enabled: bool,
) -> Result<bool, String> {
    let connection = get_connection(&app_handle)?;
    let now = chrono::Utc::now().timestamp();
    let changed = connection
        .execute(
            "UPDATE automation_tasks
             SET enabled = ?1,
                 next_run_at = CASE WHEN ?1 = 1
                     THEN ?2 + interval_minutes * 60 ELSE NULL END,
                 updated_at = datetime('now')
             WHERE id = ?3",
            params![enabled, now, task_id],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("No se encontró la tarea".to_string());
    }
    Ok(true)
}

#[tauri::command]
pub async fn delete_automation_task(
    app_handle: AppHandle,
    task_id: String,
) -> Result<bool, String> {
    let connection = get_connection(&app_handle)?;
    let changed = connection
        .execute(
            "DELETE FROM automation_tasks WHERE id = ?1",
            params![task_id],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("No se encontró la tarea".to_string());
    }
    Ok(true)
}

#[tauri::command]
pub async fn list_automation_executions(
    app_handle: AppHandle,
    limit: Option<usize>,
) -> Result<Vec<AutomationExecution>, String> {
    let connection = get_connection(&app_handle)?;
    let limit = limit.unwrap_or(MAX_HISTORY).clamp(1, MAX_HISTORY);
    let mut statement = connection
        .prepare(
            "SELECT id, task_id, task_name, action, status, result, started_at, completed_at
             FROM automation_executions ORDER BY started_at DESC LIMIT ?1",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map(params![limit as i64], |row| {
            let action = parse_database_action(row.get(3)?, 3)?;
            Ok(AutomationExecution {
                id: row.get(0)?,
                task_id: row.get(1)?,
                task_name: row.get(2)?,
                action,
                status: row.get(4)?,
                result: row.get(5)?,
                started_at: row.get(6)?,
                completed_at: row.get(7)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn run_due_automation_tasks(app_handle: AppHandle) -> Result<usize, String> {
    run_due_tasks(&app_handle).await
}

#[tauri::command]
pub async fn start_automation_scheduler(app_handle: AppHandle) -> Result<bool, String> {
    get_connection(&app_handle)?;
    if !SCHEDULER_STARTED.swap(true, Ordering::SeqCst) {
        tauri::async_runtime::spawn(async move {
            loop {
                if let Err(error) = run_due_tasks(&app_handle).await {
                    report_automation_error(&app_handle, &error);
                }
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        });
    }
    Ok(true)
}

async fn run_due_tasks(app_handle: &AppHandle) -> Result<usize, String> {
    let now = chrono::Utc::now().timestamp();
    let due_tasks = {
        let mut connection = get_connection(app_handle)?;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let due = {
            let mut statement = transaction
                .prepare(
                    "SELECT id, name, action, message, interval_minutes
                     FROM automation_tasks
                     WHERE enabled = 1 AND next_run_at IS NOT NULL AND next_run_at <= ?1",
                )
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map(params![now], |row| {
                    Ok((
                        DueTask {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            action: parse_database_action(row.get(2)?, 2)?,
                            message: row.get(3)?,
                        },
                        row.get::<_, u32>(4)?,
                    ))
                })
                .map_err(|error| error.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?
        };
        for (task, interval) in &due {
            transaction
                .execute(
                    "UPDATE automation_tasks SET next_run_at = ?1 + ?2 * 60
                     WHERE id = ?3 AND enabled = 1 AND next_run_at <= ?1",
                    params![now, interval, task.id],
                )
                .map_err(|error| error.to_string())?;
        }
        transaction.commit().map_err(|error| error.to_string())?;
        due.into_iter().map(|(task, _)| task).collect::<Vec<_>>()
    };

    let count = due_tasks.len();
    for task in due_tasks {
        execute_task(app_handle, task).await;
    }
    Ok(count)
}

async fn execute_task(app_handle: &AppHandle, task: DueTask) {
    let execution_id = uuid::Uuid::new_v4().to_string();
    let started_at = chrono::Utc::now().to_rfc3339();
    let insert_result = (|| -> Result<(), String> {
        let connection = get_connection(app_handle)?;
        connection
            .execute(
                "INSERT INTO automation_executions
                    (id, task_id, task_name, action, status, result, started_at)
                 VALUES (?1, ?2, ?3, ?4, 'running', '', ?5)",
                params![
                    execution_id,
                    task.id,
                    task.name,
                    task.action.as_str(),
                    started_at
                ],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    })();
    if let Err(error) = insert_result {
        report_automation_error(app_handle, &error);
        return;
    }

    let result = match task.action {
        AutomationAction::Backup => match app_handle.try_state::<ServerProcessState>() {
            Some(state) => {
                let active_world = crate::database::get_all_worlds(app_handle)
                    .map_err(|error| error.to_string())
                    .and_then(|worlds| {
                        worlds
                            .into_iter()
                            .find(|world| world.is_active)
                            .ok_or_else(|| "No hay un mundo activo para respaldar".to_string())
                    });
                match active_world {
                    Ok(world) => {
                        crate::worlds::create_world_backup(app_handle.clone(), state, world.id)
                            .await
                            .map(|backup| {
                                dispatch_automation_webhook_event(
                                    app_handle.clone(),
                                    AutomationWebhookEvent::BackupCompleted {
                                        backup_name: backup.name.clone(),
                                    },
                                );
                                format!("Backup de mundo completado: {}", backup.name)
                            })
                    }
                    Err(error) => Err(error),
                }
            }
            None => Err("El estado del servidor no está disponible".to_string()),
        },
        AutomationAction::Restart => match app_handle.try_state::<ServerProcessState>() {
            Some(state) => crate::server::restart_server(app_handle.clone(), state)
                .await
                .map(|_| "Servidor reiniciado".to_string()),
            None => Err("El estado del servidor no está disponible".to_string()),
        },
        AutomationAction::Say | AutomationAction::Save => {
            let command = match task.action {
                AutomationAction::Say => format!("say {}", task.message.unwrap_or_default()),
                AutomationAction::Save => "save".to_string(),
                _ => unreachable!(),
            };
            match app_handle.try_state::<ServerProcessState>() {
                Some(state) => crate::console::send_command(app_handle.clone(), state, command)
                    .await
                    .map(|_| "Comando enviado al servidor".to_string()),
                None => Err("El estado del servidor no está disponible".to_string()),
            }
        }
    };

    let (status, result) = match result {
        Ok(message) => ("completed", message),
        Err(error) => ("failed", error),
    };
    if status == "failed" {
        dispatch_automation_webhook_event(
            app_handle.clone(),
            AutomationWebhookEvent::Alert {
                title: "Tarea automatizada fallida".to_string(),
                message: format!("{}: {}", task.name, result),
            },
        );
    }
    match get_connection(app_handle) {
        Ok(connection) => {
            if let Err(error) = connection.execute(
                "UPDATE automation_executions
             SET status = ?1, result = ?2, completed_at = ?3 WHERE id = ?4",
                params![
                    status,
                    result,
                    chrono::Utc::now().to_rfc3339(),
                    execution_id
                ],
            ) {
                report_automation_error(app_handle, &error.to_string());
            }
        }
        Err(error) => report_automation_error(app_handle, &error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_action_specific_task_inputs() {
        assert!(validate_task("Backup", AutomationAction::Backup, 15, None).is_ok());
        assert!(validate_task("say", AutomationAction::Say, 1, Some("Hello")).is_ok());
        assert!(validate_task("say", AutomationAction::Say, 1, Some("bad\ncommand")).is_err());
        assert!(validate_task("say", AutomationAction::Say, 1, Some("  ")).is_err());
        assert!(validate_task("save", AutomationAction::Save, 1, Some("unexpected")).is_err());
        assert!(validate_task("save", AutomationAction::Save, 0, None).is_err());
        assert!(validate_task("   ", AutomationAction::Save, 10, None).is_err());
    }

    #[test]
    fn automation_action_serializes_as_stable_snake_case() {
        let json = serde_json::to_string(&AutomationAction::Restart).unwrap();
        assert_eq!(json, "\"restart\"");
        assert_eq!(
            serde_json::from_str::<AutomationAction>(&json).unwrap(),
            AutomationAction::Restart
        );
        assert!(AutomationAction::from_str("shell").is_err());
        assert!(parse_database_action("invalid".to_string(), 2).is_err());
    }

    #[test]
    fn webhook_validation_accepts_only_discord_https_endpoints() {
        assert!(
            validate_webhook_url("https://discord.com/api/webhooks/123456/secret-token").is_ok()
        );
        assert!(validate_webhook_url("http://discord.com/api/webhooks/1/token").is_err());
        assert!(validate_webhook_url("https://example.com/api/webhooks/1/token").is_err());
        assert!(
            validate_webhook_url("https://discord.com.evil.test/api/webhooks/1/token").is_err()
        );
    }
}
