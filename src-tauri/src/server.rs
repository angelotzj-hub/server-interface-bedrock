use crate::database::{get_server_config, update_server_config};
use crate::models::{ServerConfig, ServerStatus};
use crate::utils::get_local_app_data;
use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader, AsyncWriteExt};
use tokio::net::UdpSocket;
use tokio::process::Command as TokioCommand;

// Maximum number of recent log lines to keep
const MAX_LOG_LINES: usize = 30;

// Time in seconds to wait for server to report "Server started." before considering it failed
const SERVER_START_TIMEOUT_SECS: u64 = 10;

// Time in seconds to wait for graceful shutdown before force kill
const GRACEFUL_STOP_SECS: u64 = 20;

// CREATE_NO_WINDOW flag for Windows
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Global state for server process
pub struct ServerProcessState {
    pub process: Arc<Mutex<Option<tokio::process::Child>>>,
    pub pid: Arc<Mutex<Option<u32>>>,
    pub start_time: Arc<Mutex<Option<chrono::DateTime<chrono::Utc>>>>,
    pub server_state: Arc<Mutex<String>>,
    pub exit_code: Arc<Mutex<Option<i32>>>,
    pub server_started: Arc<Mutex<bool>>,
    pub last_lines: Arc<Mutex<VecDeque<String>>>,
    pub port: Arc<Mutex<Option<u16>>>,
}

impl Default for ServerProcessState {
    fn default() -> Self {
        Self {
            process: Arc::new(Mutex::new(None)),
            pid: Arc::new(Mutex::new(None)),
            start_time: Arc::new(Mutex::new(None)),
            server_state: Arc::new(Mutex::new("Detenido".to_string())),
            exit_code: Arc::new(Mutex::new(None)),
            server_started: Arc::new(Mutex::new(false)),
            last_lines: Arc::new(Mutex::new(VecDeque::new())),
            port: Arc::new(Mutex::new(None)),
        }
    }
}

#[tauri::command]
pub async fn get_server_status(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<ServerStatus, String> {
    let config = get_server_config(&app_handle).map_err(|e| e.to_string())?;

    let mut status = ServerStatus::default();

    // Check if process is running using sysinfo
    let pid_guard = state.pid.lock().unwrap();
    if let Some(pid) = *pid_guard {
        status.pid = Some(pid);
        status.process_alive = is_process_running_sysinfo(pid);

        if status.process_alive {
            if let Some(start_time) = *state.start_time.lock().unwrap() {
                let uptime = chrono::Utc::now() - start_time;
                status.uptime = Some(format_uptime(uptime));
            }

            // Get process memory and CPU usage using sysinfo
            if let Ok((mem, cpu)) = get_process_stats_sysinfo(pid) {
                status.memory_usage = Some(mem);
                status.cpu_usage = Some(cpu);
            }
        } else {
            // Process died - capture exit code
            status.exit_code = *state.exit_code.lock().unwrap();
        }
    }
    drop(pid_guard);

    // Get state from mutex
    let state_val = state.server_state.lock().unwrap().clone();
    status.server_state = state_val;
    status.server_started = *state.server_started.lock().unwrap();
    status.last_lines = state.last_lines.lock().unwrap().iter().cloned().collect();
    status.port = state.port.lock().unwrap().clone();
    status.is_running = status.process_alive && status.server_started;

    // If we have a server path, try to get more info
    if !config.server_path.is_empty() {
        let server_dir = PathBuf::from(&config.server_path);

        // Try to read server.properties for version and world info
        if let Ok(props) = read_server_properties(&server_dir) {
            status.version = props.get("version").cloned();
            status.current_world = props.get("level-name").cloned();
            if let Some(max_players) = props.get("max-players") {
                status.max_players = max_players.parse().unwrap_or(10);
            }
            if let Some(port) = props.get("server-port") {
                if let Ok(p) = port.parse::<u16>() {
                    *state.port.lock().unwrap() = Some(p);
                    status.port = Some(p);
                }
            }
        }
    }

    Ok(status)
}

#[tauri::command]
pub async fn start_server(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<ServerStatus, String> {
    let config = get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if config.server_path.is_empty() {
        return Err("Ruta del servidor no configurada".to_string());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let executable = server_dir.join(&config.server_executable);

    if !executable.exists() {
        return Err(format!(
            "Ejecutable del servidor no encontrado: {}",
            executable.display()
        ));
    }

    // Read server port from properties for duplicate/port check
    let server_port = read_server_properties(&server_dir)
        .ok()
        .and_then(|props| props.get("server-port"))
        .and_then(|p| p.parse::<u16>().ok());

    // Check if already running via state PID
    {
        let pid_guard = state.pid.lock().unwrap();
        if let Some(pid) = *pid_guard {
            if is_process_running_sysinfo(pid) {
                return Err("El servidor ya está en ejecución".to_string());
            }
        }
    }

    // Check if a bedrock_server.exe process already exists for this server path
    if let Some(existing_pid) = find_existing_server_process(&server_dir, &config.server_executable)? {
        return Err(format!(
            "Ya hay un proceso del servidor en ejecución (PID {}). No se puede iniciar una copia duplicada.",
            existing_pid
        ));
    }

    // Check if port is already in use
    if let Some(port) = server_port {
        if is_port_in_use(port)? {
            return Err(format!(
                "El puerto {} ya está en uso por otro proceso. Cambia el puerto en server.properties o detén el otro servidor.",
                port
            ));
        }
    }

    // Mark as starting
    *state.server_state.lock().unwrap() = "Iniciando".to_string();
    *state.exit_code.lock().unwrap() = None;
    *state.server_started.lock().unwrap() = false;
    state.last_lines.lock().unwrap().clear();

    let app_handle_for_log = app_handle.clone();
    log_to_console(
        &app_handle_for_log,
        "system",
        "info",
        &format!("Iniciando servidor desde {}", executable.display()),
    );

    // Start the server process directly (no cmd), with CREATE_NO_WINDOW
    let mut cmd = TokioCommand::new(&executable);
    cmd.current_dir(&server_dir)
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
            *state.server_state.lock().unwrap() = "Caído".to_string();
            format!("No se pudo iniciar el servidor: {}", e)
        })?;

    let pid = child.id().unwrap_or(0);
    *state.pid.lock().unwrap() = Some(pid);
    *state.start_time.lock().unwrap() = Some(chrono::Utc::now());

    // Extract stdout and stderr before storing child
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    *state.process.lock().unwrap() = Some(child);

    let port_for_ping = server_port;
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
            let mut line_count = 0u64;
            let mut started_detected = false;

            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app_handle_stdout.emit("server-log", line.clone());
                let _ = crate::database::add_console_log(
                    &app_handle_stdout,
                    &crate::models::ConsoleLog {
                        id: 0,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        level: "output".to_string(),
                        source: "server".to_string(),
                        message: line.clone(),
                        raw_line: Some(line.clone()),
                    },
                );

                // Keep last N lines
                let mut last_lines = state_stdout.last_lines.lock().unwrap();
                if last_lines.len() >= MAX_LOG_LINES {
                    last_lines.pop_front();
                }
                last_lines.push_back(line.clone());
                drop(last_lines);

                line_count += 1;

                // Detect "Server started."
                if line.contains("Server started.") || line.contains("Server started") {
                    started_detected = true;
                    *state_stdout.server_started.lock().unwrap() = true;
                    *state_stdout.server_state.lock().unwrap() = "En ejecución".to_string();
                    let _ = app_handle_log.emit("server-started", ());
                }
            }

            // Process has exited
            let exit_code = {
                let mut proc_guard = state_stdout.process.lock().unwrap();
                if let Some(mut child) = proc_guard.take() {
                    match child.try_wait() {
                        Ok(Some(status)) => status.code().unwrap_or(-1),
                        Ok(None) => {
                            // Still running somehow, kill it
                            let _ = child.kill().await;
                            -1
                        }
                        Err(_) => -1,
                    }
                } else {
                    -1
                }
            };

            *state_stdout.pid.lock().unwrap() = None;
            *state_stdout.start_time.lock().unwrap() = None;
            *state_stdout.exit_code.lock().unwrap() = Some(exit_code);
            *state_stdout.server_started.lock().unwrap() = false;

            if exit_code != 0 && !started_detected {
                *state_stdout.server_state.lock().unwrap() = "Caído".to_string();
                let _ = app_handle_stdout.emit("server-stopped", ());
            } else if started_detected {
                *state_stdout.server_state.lock().unwrap() = "Caído".to_string();
                *state_stdout.server_started.lock().unwrap() = false;
                let _ = app_handle_stdout.emit("server-stopped", ());
            } else {
                *state_stdout.server_state.lock().unwrap() = "Detenido".to_string();
                let _ = app_handle_stdout.emit("server-stopped", ());
            }
        });
    }

    // Start reading stderr
    if let Some(stderr) = stderr {
        let app_handle_stderr = app_handle_clone.clone();
        tokio::spawn(async move {
            let reader = BufReader::new(stderr).lines();
            let mut lines = reader;

            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app_handle_stderr.emit("server-log", line.clone());
                let _ = crate::database::add_console_log(
                    &app_handle_stderr,
                    &crate::models::ConsoleLog {
                        id: 0,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        level: "error".to_string(),
                        source: "server".to_string(),
                        message: line.clone(),
                        raw_line: Some(line.clone()),
                    },
                );

                let mut last_lines = state_clone.last_lines.lock().unwrap();
                if last_lines.len() >= MAX_LOG_LINES {
                    last_lines.pop_front();
                }
                last_lines.push_back(line.clone());
            }
        });
    }

    // Wait for "Server started." or timeout
    let start_wait = state.port.clone();
    if let Some(port) = port_for_ping {
        let app_handle_ping = app_handle.clone();
        let state_ping = state.clone();
        tokio::spawn(async move {
            let mut waited = 0;
            while waited < SERVER_START_TIMEOUT_SECS {
                tokio::time::sleep(Duration::from_secs(1)).await;
                waited += 1;

                let started = *state_ping.server_started.lock().unwrap();
                if started {
                    // Try RakNet ping
                    match send_raknet_ping("127.0.0.1", port).await {
                        Ok(true) => {
                            let _ = state_ping.port.lock().unwrap();
                            let _ = app_handle_ping.emit("server-ready", port);
                        }
                        Ok(false) => {
                            // Server started but not responding to ping yet
                        }
                        Err(_) => {}
                    }
                    break;
                }

                // Check if process died
                let pid_guard = state_ping.pid.lock().unwrap();
                let pid_alive = pid_guard.map_or(false, |p| is_process_running_sysinfo(*p));
                drop(pid_guard);

                if !pid_alive {
                    break;
                }
            }

            // If we timed out without "Server started.", mark as failed
            let started = *state_ping.server_started.lock().unwrap();
            if !started {
                *state_ping.server_state.lock().unwrap() = "Caído".to_string();
                let _ = app_handle_ping.emit("server-failed", "El servidor no respondió a tiempo (timeout de 10s). Revisa la consola para ver los errores.");
            }
        });
    }

    log_to_console(
        &app_handle,
        "system",
        "info",
        &format!("Servidor iniciado con PID {}", pid),
    );

    // Return updated status
    get_server_status(app_handle, state).await
}

#[tauri::command]
pub async fn stop_server(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<ServerStatus, String> {
    let pid = {
        let guard = state.pid.lock().unwrap();
        *guard
    };

    if let Some(pid) = pid {
        if is_process_running_sysinfo(pid) {
            // Mark as stopping
            *state.server_state.lock().unwrap() = "Deteniéndose".to_string();

            // Send stop command via stdin first
            let child = {
                let mut guard = state.process.lock().unwrap();
                guard.take()
            };

            if let Some(mut child) = child {
                if let Some(stdin) = child.stdin.take() {
                    let mut stdin = stdin;
                    let _ = stdin.write_all(b"stop\n").await;
                    let _ = stdin.flush().await;
                }
                *state.process.lock().unwrap() = Some(child);
            }

            // Wait for graceful shutdown (up to 20 seconds)
            let mut waited = 0;
            while waited < GRACEFUL_STOP_SECS && is_process_running_sysinfo(pid) {
                tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                waited += 1;
            }

            // Force kill if still running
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
            *state.server_state.lock().unwrap() = "Detenido".to_string();
            *state.server_started.lock().unwrap() = false;

            log_to_console(&app_handle, "system", "info", "Servidor detenido");
        }
    }

    get_server_status(app_handle, state).await
}

#[tauri::command]
pub async fn restart_server(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<ServerStatus, String> {
    let _ = stop_server(app_handle.clone(), state.clone()).await;
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
    start_server(app_handle, state).await
}

#[tauri::command]
pub async fn detect_server_installation(
    app_handle: AppHandle,
    path: String,
) -> Result<ServerDetectionResult, String> {
    let server_dir = PathBuf::from(&path);

    if !server_dir.exists() {
        return Err("Directory does not exist".to_string());
    }

    let executable = server_dir.join("bedrock_server.exe");
    let has_executable = executable.exists();

    let mut result = ServerDetectionResult {
        path: path.clone(),
        has_executable,
        executable_name: "bedrock_server.exe".to_string(),
        server_properties_exists: server_dir.join("server.properties").exists(),
        behavior_packs_exists: server_dir.join("behavior_packs").exists(),
        resource_packs_exists: server_dir.join("resource_packs").exists(),
        worlds_exists: server_dir.join("worlds").exists(),
        playit_exists: server_dir.join("playit.exe").exists()
            || server_dir
                .join("tools")
                .join("playit")
                .join("playit.exe")
                .exists()
            || server_dir.join("tools").join("playit.exe").exists(),
        version: None,
        level_name: None,
        max_players: None,
        port: None,
        gamemode: None,
        difficulty: None,
    };

    if let Ok(props) = read_server_properties(&server_dir) {
        result.version = props.get("version").cloned();
        result.level_name = props.get("level-name").cloned();
        result.max_players = props.get("max-players").cloned();
        result.port = props.get("server-port").cloned();
        result.gamemode = props.get("gamemode").cloned();
        result.difficulty = props.get("difficulty").cloned();
    }

    Ok(result)
}

#[tauri::command]
pub async fn validate_server_path(path: String) -> Result<bool, String> {
    let server_dir = PathBuf::from(&path);
    let executable = server_dir.join("bedrock_server.exe");
    Ok(server_dir.exists() && executable.exists())
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ServerDetectionResult {
    pub path: String,
    pub has_executable: bool,
    pub executable_name: String,
    pub server_properties_exists: bool,
    pub behavior_packs_exists: bool,
    pub resource_packs_exists: bool,
    pub worlds_exists: bool,
    pub playit_exists: bool,
    pub version: Option<String>,
    pub level_name: Option<String>,
    pub max_players: Option<String>,
    pub port: Option<String>,
    pub gamemode: Option<String>,
    pub difficulty: Option<String>,
}

pub(crate) fn read_server_properties(
    server_dir: &PathBuf,
) -> Result<std::collections::HashMap<String, String>> {
    let props_path = server_dir.join("server.properties");
    let content = std::fs::read_to_string(props_path)?;
    let mut props = std::collections::HashMap::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            props.insert(key.trim().to_string(), value.trim().to_string());
        }
    }

    Ok(props)
}

fn is_process_running_sysinfo(pid: u32) -> bool {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.process(sysinfo::Pid::from_u32(pid)).is_some()
}

fn get_process_stats_sysinfo(pid: u32) -> Result<(u64, f32)> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    if let Some(process) = sys.process(sysinfo::Pid::from_u32(pid)) {
        let memory = process.memory();
        let cpu = process.cpu_usage();
        Ok((memory, cpu))
    } else {
        Ok((0, 0.0))
    }
}

/// Check if a specific TCP/UDP port is in use on localhost
fn is_port_in_use(port: u16) -> Result<bool> {
    // Try to bind to the port; if it fails, the port is in use
    match std::net::TcpListener::bind(("127.0.0.1", port)) {
        Ok(_) => Ok(false),
        Err(_) => Ok(true),
    }
}

/// Find an existing bedrock_server.exe process for the given server directory
pub fn find_existing_server_process(
    server_dir: &PathBuf,
    executable_name: &str,
) -> Result<Option<u32>> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let exe_path = server_dir.join(executable_name);
    let exe_canonical = match exe_path.canonicalize() {
        Ok(p) => p,
        Err(_) => return Ok(None),
    };

    for (pid, process) in sys.processes() {
        if process.name() == executable_name {
            if let Some(exe) = process.exe() {
                if exe == exe_canonical {
                    return Ok(Some(pid.as_u32()));
                }
            }
        }
    }

    Ok(None)
}

/// Send a RakNet Unconnected Ping to a Bedrock server and wait for a pong
pub async fn send_raknet_ping(host: &str, port: u16) -> Result<bool> {
    let addr = format!("{}:{}", host, port);
    let socket = UdpSocket::bind("0.0.0.0:0").await?;

    // RakNet Unconnected Ping packet:
    // 0x00 + 16 bytes of 0xFF (magic) + int64 ping ID
    let mut packet = Vec::with_capacity(25);
    packet.push(0x00);
    packet.extend(std::iter::repeat(0xFFu8).take(16));
    packet.extend(&1i64.to_be_bytes()); // ping ID

    socket.send_to(&packet, &addr.parse::<std::net::SocketAddr>()?).await?;

    // Wait up to 3 seconds for a response
    let mut buf = [0u8; 1024];
    let _ = socket.set_read_timeout(Some(Duration::from_secs(3)));

    match socket.recv_from(&mut buf).await {
        Ok((_size, _)) => Ok(true),
        Err(_) => Ok(false),
    }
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
