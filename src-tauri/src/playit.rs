use crate::database::{get_playit_config, update_playit_config};
use crate::models::{PlayitConfig, PlayitStatus, TunnelInfo};
use crate::utils::get_local_app_data;
use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader, AsyncWriteExt};
use tokio::process::Command as TokioCommand;

const MAX_PLAYIT_LOG_LINES: usize = 30;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub struct PlayitProcessState {
    pub process: Arc<Mutex<Option<tokio::process::Child>>>,
    pub pid: Arc<Mutex<Option<u32>>>,
    pub start_time: Arc<Mutex<Option<chrono::DateTime<chrono::Utc>>>>,
    pub tunnel_state: Arc<Mutex<String>>,
    pub claim_link: Arc<Mutex<Option<String>>>,
    pub last_lines: Arc<Mutex<VecDeque<String>>>,
}

impl Default for PlayitProcessState {
    fn default() -> Self {
        Self {
            process: Arc::new(Mutex::new(None)),
            pid: Arc::new(Mutex::new(None)),
            start_time: Arc::new(Mutex::new(None)),
            tunnel_state: Arc::new(Mutex::new("No detectado".to_string())),
            claim_link: Arc::new(Mutex::new(None)),
            last_lines: Arc::new(Mutex::new(VecDeque::new())),
        }
    }
}

#[tauri::command]
pub async fn get_playit_status(
    app_handle: AppHandle,
    state: State<'_, PlayitProcessState>,
) -> Result<PlayitStatus, String> {
    let config = get_playit_config(&app_handle).map_err(|e| e.to_string())?;

    let mut status = PlayitStatus {
        is_running: false,
        pid: None,
        is_authenticated: config.is_authenticated,
        tunnel_info: config.tunnel_id.as_ref().map(|id| TunnelInfo {
            tunnel_id: id.clone(),
            port: config.tunnel_port.unwrap_or(0),
            protocol: config.tunnel_protocol.clone().unwrap_or_default(),
            address: format!("{}:{}", id, config.tunnel_port.unwrap_or(0)),
            is_active: false,
        }),
        uptime: None,
        tunnel_state: state.tunnel_state.lock().unwrap().clone(),
        claim_link: state.claim_link.lock().unwrap().clone(),
        last_lines: state.last_lines.lock().unwrap().iter().cloned().collect(),
    };

    let pid_guard = state.pid.lock().unwrap();
    if let Some(pid) = *pid_guard {
        status.pid = Some(pid);
        status.is_running = is_process_running_sysinfo(pid);

        if status.is_running {
            if let Some(start_time) = *state.start_time.lock().unwrap() {
                let uptime = chrono::Utc::now() - start_time;
                status.uptime = Some(format_uptime(uptime));
            }
            status.tunnel_info.as_mut().map(|t| t.is_active = true);
        } else {
            status.tunnel_state = "Proceso detenido".to_string();
        }
    }
    drop(pid_guard);

    // DEMO data for development
    if !status.is_running {
        let db_conn = crate::database::get_db_connection(&app_handle);
        if let Ok(conn) = db_conn {
            let mut stmt = conn
                .prepare("SELECT value FROM config WHERE key = 'show_demo_data'")
                .ok();
            if let Some(mut stmt) = stmt {
                let show_demo: bool = stmt.query_row([], |row| row.get(0)).unwrap_or(true);
                if show_demo {
                    status.is_running = false;
                    status.is_authenticated = false;
                }
            }
        }
    }

    Ok(status)
}

#[tauri::command]
pub async fn start_playit(
    app_handle: AppHandle,
    state: State<'_, PlayitProcessState>,
) -> Result<PlayitStatus, String> {
    let config = get_playit_config(&app_handle).map_err(|e| e.to_string())?;

    if config.executable_path.is_empty() {
        return Err("Ruta del ejecutable de Playit no configurada".to_string());
    }

    let executable = PathBuf::from(&config.executable_path);

    if !executable.exists() {
        return Err(format!(
            "Ejecutable de Playit no encontrado: {}",
            executable.display()
        ));
    }

    // Check if already running
    let pid = {
        let guard = state.pid.lock().unwrap();
        *guard
    };

    if let Some(pid) = pid {
        if is_process_running_sysinfo(pid) {
            return Err("Playit ya está en ejecución".to_string());
        }
    }

    // Mark state
    *state.tunnel_state.lock().unwrap() = "Proceso iniciado".to_string();
    *state.claim_link.lock().unwrap() = None;

    let app_handle_for_log = app_handle.clone();
    log_to_console(
        &app_handle_for_log,
        "system",
        "info",
        &format!("Iniciando Playit desde {}", executable.display()),
    );

    // Start playit with CREATE_NO_WINDOW
    let mut cmd = TokioCommand::new(&executable);
    cmd.current_dir(executable.parent().unwrap_or_else(|| Path::new(".")))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| {
            *state.tunnel_state.lock().unwrap() = "Error al iniciar".to_string();
            format!("No se pudo iniciar Playit: {}", e)
        })?;

    let pid = child.id().unwrap_or(0);
    *state.pid.lock().unwrap() = Some(pid);
    *state.start_time.lock().unwrap() = Some(chrono::Utc::now());

    // Extract stdout and stderr before storing child
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    *state.process.lock().unwrap() = Some(child);

    let app_handle_clone = app_handle.clone();
    let pid_clone = state.pid.clone();
    let process_clone = state.process.clone();
    let start_time_clone = state.start_time.clone();
    let state_clone = state.clone();
    let app_handle_inner = app_handle.clone();

    // Start reading stdout
    if let Some(stdout) = stdout {
        let app_handle_stdout = app_handle_clone.clone();
        let pid_stdout = pid_clone.clone();
        let process_stdout = process_clone.clone();
        let start_time_stdout = start_time_clone.clone();
        let state_stdout = state_clone.clone();
        let app_handle_log = app_handle_inner.clone();

        tokio::spawn(async move {
            let reader = BufReader::new(stdout).lines();
            let mut lines = reader;

            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app_handle_stdout.emit("playit-log", line.clone());
                let _ = crate::database::add_console_log(
                    &app_handle_stdout,
                    &crate::models::ConsoleLog {
                        id: 0,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        level: "output".to_string(),
                        source: "playit".to_string(),
                        message: line.clone(),
                        raw_line: Some(line.clone()),
                    },
                );

                // Keep last N lines
                let mut last_lines = state_stdout.last_lines.lock().unwrap();
                if last_lines.len() >= MAX_PLAYIT_LOG_LINES {
                    last_lines.pop_front();
                }
                last_lines.push_back(line.clone());
                drop(last_lines);

                // Parse tunnel info from logs
                parse_tunnel_info(&app_handle_log, &state_stdout, &line).await;
            }

            // Process has exited
            let _ = app_handle_stdout.emit("playit-stopped", ());
            *pid_stdout.lock().unwrap() = None;
            *process_stdout.lock().unwrap() = None;
            *start_time_stdout.lock().unwrap() = None;
            *state_stdout.tunnel_state.lock().unwrap() = "Proceso detenido".to_string();
        });
    }

    // Start reading stderr
    if let Some(stderr) = stderr {
        let app_handle_stderr = app_handle_clone.clone();
        tokio::spawn(async move {
            let reader = BufReader::new(stderr).lines();
            let mut lines = reader;

            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app_handle_stderr.emit("playit-log", line.clone());
                let _ = crate::database::add_console_log(
                    &app_handle_stderr,
                    &crate::models::ConsoleLog {
                        id: 0,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        level: "error".to_string(),
                        source: "playit".to_string(),
                        message: line.clone(),
                        raw_line: Some(line.clone()),
                    },
                );

                let mut last_lines = state_clone.last_lines.lock().unwrap();
                if last_lines.len() >= MAX_PLAYIT_LOG_LINES {
                    last_lines.pop_front();
                }
                last_lines.push_back(line.clone());
            }
        });
    }

    log_to_console(
        &app_handle,
        "system",
        "info",
        &format!("Playit iniciado con PID {}", pid),
    );

    get_playit_status(app_handle, state).await
}

#[tauri::command]
pub async fn stop_playit(
    app_handle: AppHandle,
    state: State<'_, PlayitProcessState>,
) -> Result<PlayitStatus, String> {
    let pid = {
        let guard = state.pid.lock().unwrap();
        *guard
    };

    if let Some(pid) = pid {
        if is_process_running_sysinfo(pid) {
            // Send Ctrl+C or stop command
            let child = {
                let mut guard = state.process.lock().unwrap();
                guard.take()
            };

            if let Some(mut child) = child {
                if let Some(stdin) = child.stdin.take() {
                    let mut stdin = stdin;
                    let _ = stdin.write_all(b"exit\n").await;
                    let _ = stdin.flush().await;
                }
                *state.process.lock().unwrap() = Some(child);
            }

            // Wait for graceful shutdown
            let mut waited = 0;
            while waited < 10 && is_process_running_sysinfo(pid) {
                tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                waited += 1;
            }

            // Force kill if still running using sysinfo
            if is_process_running_sysinfo(pid) {
                let mut sys = sysinfo::System::new();
                sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
                if let Some(process) = sys.process(pid) {
                    let _ = process.kill();
                }
            }

            *state.pid.lock().unwrap() = None;
            *state.process.lock().unwrap() = None;
            *state.start_time.lock().unwrap() = None;
            *state.tunnel_state.lock().unwrap() = "No detectado".to_string();
            *state.claim_link.lock().unwrap() = None;

            log_to_console(&app_handle, "system", "info", "Playit detenido");
        }
    }

    get_playit_status(app_handle, state).await
}

#[tauri::command]
pub async fn detect_playit(
    app_handle: AppHandle,
    server_path: String,
) -> Result<PlayitDetectionResult, String> {
    let server_dir = PathBuf::from(&server_path);

    // Check multiple possible locations for Playit executable
    let playit_paths = [
        server_dir.join("playit.exe"), // Server root
        server_dir.join("tools").join("playit").join("playit.exe"), // tools/playit/
        server_dir.join("tools").join("playit.exe"), // tools/
    ];

    let executable_path = playit_paths.iter().find(|p| p.exists());
    let found = executable_path.is_some();
    let path = executable_path
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut result = PlayitDetectionResult {
        found,
        path,
        is_authenticated: false,
        config_exists: false,
    };

    // Check for authentication config files
    let config_paths = [
        server_dir.join("tools").join("playit").join("config.yaml"),
        server_dir.join("tools").join("playit").join(".playit"),
        server_dir.join("config.yaml"),
        server_dir.join(".playit"),
        get_local_app_data().join("playit").join("config.yaml"),
    ];

    for config_path in &config_paths {
        if config_path.exists() {
            result.config_exists = true;
            if let Ok(content) = std::fs::read_to_string(config_path) {
                if content.contains("auth")
                    || content.contains("token")
                    || content.contains("claim")
                {
                    result.is_authenticated = true;
                    break;
                }
            }
        }
    }

    Ok(result)
}

#[tauri::command]
pub async fn get_tunnel_info(app_handle: AppHandle) -> Result<Option<TunnelInfo>, String> {
    let config = get_playit_config(&app_handle).map_err(|e| e.to_string())?;

    if let Some(tunnel_id) = &config.tunnel_id {
        Ok(Some(TunnelInfo {
            tunnel_id: tunnel_id.clone(),
            port: config.tunnel_port.unwrap_or(0),
            protocol: config.tunnel_protocol.unwrap_or_default(),
            address: format!("{}:{}", tunnel_id, config.tunnel_port.unwrap_or(0)),
            is_active: false,
        }))
    } else {
        Ok(None)
    }
}

#[derive(serde::Serialize)]
pub struct PlayitDetectionResult {
    pub found: bool,
    pub path: String,
    pub is_authenticated: bool,
    pub config_exists: bool,
}

async fn parse_tunnel_info(app_handle: &AppHandle, line: &str) {
    // Parse playit logs for tunnel information
    // Example: "Tunnel created: tcp://abc123.playit.gg:12345"
    if line.contains("Tunnel created") || line.contains("tunnel") {
        // Try to extract tunnel info
        // This would need to be adjusted based on actual playit output format
    }
}

fn is_process_running(pid: u32) -> bool {
    #[cfg(windows)]
    {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {}", pid), "/NH"])
            .output();

        if let Ok(output) = output {
            let stdout = String::from_utf8_lossy(&output.stdout);
            return stdout.contains(&pid.to_string());
        }
        false
    }
    #[cfg(not(windows))]
    {
        let output = Command::new("kill").args(["-0", &pid.to_string()]).output();
        output.map(|o| o.status.success()).unwrap_or(false)
    }
}

fn format_uptime(duration: chrono::Duration) -> String {
    let total_seconds = duration.num_seconds();
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    if hours > 0 {
        format!("{}h {}m {}s", hours, minutes, seconds)
    } else if minutes > 0 {
        format!("{}m {}s", minutes, seconds)
    } else {
        format!("{}s", seconds)
    }
}

fn log_to_console(app_handle: &AppHandle, source: &str, level: &str, message: &str) {
    let _ = crate::database::add_console_log(
        app_handle,
        &crate::models::ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: level.to_string(),
            source: source.to_string(),
            message: message.to_string(),
            raw_line: Some(message.to_string()),
        },
    );
}
