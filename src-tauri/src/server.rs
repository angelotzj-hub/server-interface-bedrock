use crate::database::get_server_config;
use crate::models::{ConsoleLog, ServerStatus};
use anyhow::Result;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UdpSocket;
use tokio::process::Command as TokioCommand;

// Maximum number of recent log lines to keep (used to explain crashes)
const MAX_LOG_LINES: usize = 30;

// Bedrock can take a while on the first world load. No "En ejecución" until "Server started."
const SERVER_START_TIMEOUT_SECS: u64 = 60;

// Time to wait for a graceful shutdown after sending "stop"
const GRACEFUL_STOP_SECS: u64 = 20;

// CREATE_NO_WINDOW: avoids the flashing console window on Windows
#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x08000000;

// RakNet offline ping magic
const RAKNET_MAGIC: [u8; 16] = [
    0x00, 0xff, 0xff, 0x00, 0xfe, 0xfe, 0xfe, 0xfe, 0xfd, 0xfd, 0xfd, 0xfd, 0x12, 0x34, 0x56, 0x78,
];

#[derive(Clone)]
struct Handles {
    stdin: Arc<tokio::sync::Mutex<Option<tokio::process::ChildStdin>>>,
    pid: Arc<Mutex<Option<u32>>>,
    start_time: Arc<Mutex<Option<chrono::DateTime<chrono::Utc>>>>,
    server_state: Arc<Mutex<String>>,
    exit_code: Arc<Mutex<Option<i32>>>,
    server_started: Arc<Mutex<bool>>,
    last_lines: Arc<Mutex<VecDeque<String>>>,
    port: Arc<Mutex<Option<u16>>>,
    stop_requested: Arc<Mutex<bool>>,
}

/// Global state for the Bedrock server process.
pub struct ServerProcessState {
    /// Kept here so commands can be written to the server's stdin.
    pub stdin: Arc<tokio::sync::Mutex<Option<tokio::process::ChildStdin>>>,
    pub pid: Arc<Mutex<Option<u32>>>,
    pub start_time: Arc<Mutex<Option<chrono::DateTime<chrono::Utc>>>>,
    pub server_state: Arc<Mutex<String>>,
    pub exit_code: Arc<Mutex<Option<i32>>>,
    pub server_started: Arc<Mutex<bool>>,
    pub last_lines: Arc<Mutex<VecDeque<String>>>,
    pub port: Arc<Mutex<Option<u16>>>,
    pub stop_requested: Arc<Mutex<bool>>,
}

impl Default for ServerProcessState {
    fn default() -> Self {
        Self {
            stdin: Arc::new(tokio::sync::Mutex::new(None)),
            pid: Arc::new(Mutex::new(None)),
            start_time: Arc::new(Mutex::new(None)),
            server_state: Arc::new(Mutex::new("Detenido".to_string())),
            exit_code: Arc::new(Mutex::new(None)),
            server_started: Arc::new(Mutex::new(false)),
            last_lines: Arc::new(Mutex::new(VecDeque::new())),
            port: Arc::new(Mutex::new(None)),
            stop_requested: Arc::new(Mutex::new(false)),
        }
    }
}

impl ServerProcessState {
    fn handles(&self) -> Handles {
        Handles {
            stdin: self.stdin.clone(),
            pid: self.pid.clone(),
            start_time: self.start_time.clone(),
            server_state: self.server_state.clone(),
            exit_code: self.exit_code.clone(),
            server_started: self.server_started.clone(),
            last_lines: self.last_lines.clone(),
            port: self.port.clone(),
            stop_requested: self.stop_requested.clone(),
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

    let pid = *state.pid.lock().unwrap();
    if let Some(pid) = pid {
        status.pid = Some(pid);
        status.process_alive = is_process_running_sysinfo(pid);

        if status.process_alive {
            if let Some(start_time) = *state.start_time.lock().unwrap() {
                let uptime = chrono::Utc::now() - start_time;
                status.uptime = Some(format_uptime(uptime));
            }
            if let Ok((mem, cpu)) = get_process_stats_sysinfo(pid) {
                status.memory_usage = Some(mem);
                status.cpu_usage = Some(cpu);
            }
        } else {
            status.exit_code = *state.exit_code.lock().unwrap();
        }
    }

    status.server_state = state.server_state.lock().unwrap().clone();
    status.server_started = *state.server_started.lock().unwrap();
    status.last_lines = state.last_lines.lock().unwrap().iter().cloned().collect();
    status.port = *state.port.lock().unwrap();
    status.is_running = status.process_alive && status.server_started;

    let mut transport: Option<String> = None;
    if !config.server_path.trim().is_empty() {
        let server_dir = PathBuf::from(&config.server_path);
        if let Ok(props) = read_server_properties(&server_dir) {
            transport = props.get("transport").cloned();
            status.current_world = props.get("level-name").cloned();
            if let Some(max_players) = props.get("max-players") {
                status.max_players = max_players.trim().parse().unwrap_or(10);
            }
            if let Some(port) = props
                .get("server-port")
                .and_then(|p| p.trim().parse::<u16>().ok())
            {
                *state.port.lock().unwrap() = Some(port);
                status.port = Some(port);
            }
        }
    }

    // "Server started." is what puts the server in "En ejecución"; the ping is an
    // extra verification. RakNet does not apply to the nethernet transport.
    if status.process_alive && status.server_started {
        if let Some(port) = status.port {
            let raknet = transport
                .as_deref()
                .map(|t| t.eq_ignore_ascii_case("raknet"))
                .unwrap_or(false);
            if raknet {
                status.port_responding = send_raknet_ping("127.0.0.1", port).await.unwrap_or(false);
            }
        }
    }

    status.transport = transport;
    status.error_hint = build_error_hint(&status);

    Ok(status)
}

#[tauri::command]
pub async fn start_server(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<ServerStatus, String> {
    let config = get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if config.server_path.trim().is_empty() {
        return Err("Ruta del servidor no configurada".to_string());
    }

    let server_dir = dunce::simplified(&PathBuf::from(&config.server_path)).to_path_buf();
    if !server_dir.exists() {
        return Err(format!(
            "La carpeta del servidor no existe: {}",
            server_dir.display()
        ));
    }

    let executable = resolve_executable(&server_dir, &config.server_executable);
    let executable = dunce::simplified(&executable).to_path_buf();

    if !executable.exists() {
        return Err(format!(
            "Ejecutable del servidor no encontrado: {}",
            executable.display()
        ));
    }

    let props = read_server_properties(&server_dir).unwrap_or_default();
    let server_port = props
        .get("server-port")
        .and_then(|p| p.trim().parse::<u16>().ok());
    let level_name = props.get("level-name").cloned().unwrap_or_default();

    // Already running according to our own state?
    {
        let pid = *state.pid.lock().unwrap();
        if let Some(pid) = pid {
            if is_process_running_sysinfo(pid) {
                return Err("El servidor ya está en ejecución".to_string());
            }
        }
    }

    // Duplicate protection: same executable, even if it was not started by us.
    if let Some(existing_pid) = find_existing_server_process(&server_dir, &executable) {
        return Err(format!(
            "Ya hay un proceso del servidor en ejecución (PID {}). No se iniciará una copia duplicada.",
            existing_pid
        ));
    }

    // Port conflict: warn, but still try. Bedrock (especially transport=nethernet)
    // may bind IPv6 or succeed even when IPv4 is taken; if it really cannot bind it
    // will exit with an error and be reported as "Caído".
    if let Some(port) = server_port {
        if is_udp_port_in_use(port) {
            log_to_console(
                &app_handle,
                "system",
                "warn",
                &format!(
                    "El puerto UDP {} parece estar en uso. Se intentará iniciar igualmente; si falla, se mostrará el error real.",
                    port
                ),
            );
        }
    }

    if !level_name.is_empty()
        && !server_dir.join("worlds").join(&level_name).exists()
        && !server_dir.join(&level_name).exists()
    {
        log_to_console(
            &app_handle,
            "system",
            "warn",
            &format!(
                "El mundo '{}' no existe todavía; el servidor intentará crearlo.",
                level_name
            ),
        );
    }

    // Reset state
    *state.server_state.lock().unwrap() = "Iniciando".to_string();
    *state.exit_code.lock().unwrap() = None;
    *state.server_started.lock().unwrap() = false;
    *state.stop_requested.lock().unwrap() = false;
    *state.port.lock().unwrap() = server_port;
    state.last_lines.lock().unwrap().clear();
    *state.stdin.lock().await = None;

    log_to_console(
        &app_handle,
        "system",
        "info",
        &format!("Iniciando servidor: {}", executable.display()),
    );

    // Launch bedrock_server.exe directly (no cmd), hidden window, working dir = server root.
    let mut cmd = TokioCommand::new(&executable);
    cmd.current_dir(&server_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            *state.server_state.lock().unwrap() = "Caído".to_string();
            let msg = format!("No se pudo iniciar el servidor: {}", e);
            log_to_console(&app_handle, "system", "error", &msg);
            return Err(msg);
        }
    };

    let pid = child.id().unwrap_or(0);
    *state.pid.lock().unwrap() = Some(pid);
    *state.start_time.lock().unwrap() = Some(chrono::Utc::now());

    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    *state.stdin.lock().await = stdin;

    let handles = state.handles();

    log_to_console(
        &app_handle,
        "system",
        "info",
        &format!("Servidor lanzado con PID {}", pid),
    );

    // Live stdout: console + "Server started." detection
    if let Some(stdout) = stdout {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                push_recent_line(&h, &line);
                let _ = app.emit("server-log", line.clone());
                log_to_console(&app, "output", "server", &line);

                if line.contains("Server started.") || line.contains("Server started") {
                    let already = *h.server_started.lock().unwrap();
                    *h.server_started.lock().unwrap() = true;
                    *h.server_state.lock().unwrap() = "En ejecución".to_string();
                    if !already {
                        let _ = app.emit("server-started", ());
                    }
                }

                if line.contains("Player connected:")
                    || line.contains("Player disconnected:")
                    || line.contains("players online:")
                {
                    let _ = app.emit("server-players-updated", line.clone());
                }
            }
        });
    }

    // stderr is also surfaced in the console so failures are visible.
    if let Some(stderr) = stderr {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                push_recent_line(&h, &line);
                let _ = app.emit("server-log", line.clone());
                log_to_console(&app, "error", "server", &line);
            }
        });
    }

    // Monitor: owns the child, captures the exit code, prevents "fake running".
    {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            let exit_code = match child.wait().await {
                Ok(status) => status.code().unwrap_or(-1),
                Err(_) => -1,
            };

            let was_started = *h.server_started.lock().unwrap();
            let was_stopping = *h.stop_requested.lock().unwrap();

            *h.exit_code.lock().unwrap() = Some(exit_code);
            *h.pid.lock().unwrap() = None;
            *h.start_time.lock().unwrap() = None;
            *h.server_started.lock().unwrap() = false;
            *h.stdin.lock().await = None;

            let new_state = if was_stopping {
                "Detenido"
            } else {
                "Caído"
            };
            *h.server_state.lock().unwrap() = new_state.to_string();

            let _ = app.emit(
                "server-exited",
                serde_json::json!({
                    "code": exit_code,
                    "started": was_started,
                    "state": new_state,
                }),
            );
            let _ = app.emit("server-stopped", ());

            if !was_stopping {
                log_to_console(
                    &app,
                    "system",
                    "error",
                    &format!(
                        "El servidor terminó de forma inesperada (código {}). Revisa las últimas líneas del log.",
                        exit_code
                    ),
                );
            }
        });
    }

    // Watchdog: if it never prints "Server started.", do not leave it looking healthy.
    {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            for _ in 0..SERVER_START_TIMEOUT_SECS {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if *h.server_started.lock().unwrap() {
                    return;
                }
                let pid = *h.pid.lock().unwrap();
                let alive = pid.map(is_process_running_sysinfo).unwrap_or(false);
                if !alive {
                    return;
                }
            }
            if !*h.server_started.lock().unwrap() {
                let stopping = *h.stop_requested.lock().unwrap();
                if !stopping {
                    *h.server_state.lock().unwrap() = "Caído".to_string();
                    log_to_console(
                        &app,
                        "system",
                        "error",
                        &format!(
                            "El servidor no mostró 'Server started.' en {} s. Revisa la consola.",
                            SERVER_START_TIMEOUT_SECS
                        ),
                    );
                    let _ = app.emit("server-started-timeout", ());
                }
            }
        });
    }

    get_server_status(app_handle, state).await
}

#[tauri::command]
pub async fn stop_server(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<ServerStatus, String> {
    let pid_opt = *state.pid.lock().unwrap();

    if let Some(pid) = pid_opt {
        if is_process_running_sysinfo(pid) {
            *state.server_state.lock().unwrap() = "Deteniéndose".to_string();
            *state.stop_requested.lock().unwrap() = true;
            log_to_console(&app_handle, "system", "info", "Enviando 'stop' al servidor...");

            {
                let mut guard = state.stdin.lock().await;
                if let Some(stdin) = guard.as_mut() {
                    let _ = stdin.write_all(b"stop\n").await;
                    let _ = stdin.flush().await;
                }
            }

            let started = std::time::Instant::now();
            while started.elapsed() < Duration::from_secs(GRACEFUL_STOP_SECS)
                && is_process_running_sysinfo(pid)
            {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }

            if is_process_running_sysinfo(pid) {
                log_to_console(
                    &app_handle,
                    "system",
                    "warn",
                    "El servidor no se detuvo en 20 s; forzando el cierre.",
                );
                force_kill_pid(pid);

                let force_start = std::time::Instant::now();
                while force_start.elapsed() < Duration::from_secs(5)
                    && is_process_running_sysinfo(pid)
                {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                }
            }

            if !is_process_running_sysinfo(pid) {
                *state.pid.lock().unwrap() = None;
                *state.start_time.lock().unwrap() = None;
                *state.server_started.lock().unwrap() = false;
                *state.stdin.lock().await = None;
                *state.server_state.lock().unwrap() = "Detenido".to_string();
            }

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
    tokio::time::sleep(Duration::from_secs(2)).await;
    start_server(app_handle, state).await
}

#[tauri::command]
pub async fn detect_server_installation(
    app_handle: AppHandle,
    path: String,
) -> Result<ServerDetectionResult, String> {
    let _ = &app_handle;
    let server_dir = dunce::simplified(&PathBuf::from(&path)).to_path_buf();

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
        playit_exists: crate::playit::find_playit_executable(&server_dir).is_some(),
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
    server_dir: &Path,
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

/// Resolve the configured executable. It may be a full path or just a file name.
pub(crate) fn resolve_executable(server_dir: &Path, configured: &str) -> PathBuf {
    let path = PathBuf::from(configured.trim());
    if path.is_absolute() {
        path
    } else if configured.trim().is_empty() {
        server_dir.join("bedrock_server.exe")
    } else {
        server_dir.join(path)
    }
}

pub(crate) fn is_process_running_sysinfo(pid: u32) -> bool {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.process(sysinfo::Pid::from_u32(pid)).is_some()
}

fn get_process_stats_sysinfo(pid: u32) -> Result<(u64, f32)> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    if let Some(process) = sys.process(sysinfo::Pid::from_u32(pid)) {
        Ok((process.memory(), process.cpu_usage()))
    } else {
        Ok((0, 0.0))
    }
}

/// Bedrock listens on UDP (IPv4 and/or IPv6). Check both families; a TCP bind
/// would never detect a conflict.
fn is_udp_port_in_use(port: u16) -> bool {
    let v4 = std::net::UdpSocket::bind(("0.0.0.0", port)).is_err();
    let v6 = std::net::UdpSocket::bind(("::", port)).is_err();
    v4 || v6
}

fn force_kill_pid(pid: u32) {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    if let Some(process) = sys.process(sysinfo::Pid::from_u32(pid)) {
        let _ = process.kill();
    }

    // Fallback: taskkill with a hidden window (never a flashing console).
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

/// Find a bedrock_server.exe that is already running for this server folder.
pub(crate) fn find_existing_server_process(
    server_dir: &Path,
    executable: &Path,
) -> Option<u32> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let target = executable
        .canonicalize()
        .unwrap_or_else(|_| executable.to_path_buf());
    let target_name = executable
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let target_dir = server_dir
        .canonicalize()
        .unwrap_or_else(|_| server_dir.to_path_buf());

    for (pid, process) in sys.processes() {
        if let Some(exe) = process.exe() {
            let exe_canonical = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
            if exe_canonical == target {
                return Some(pid.as_u32());
            }
            let same_name = exe_canonical
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.to_lowercase() == target_name)
                .unwrap_or(false);
            let same_dir = exe_canonical
                .parent()
                .map(|parent| parent == target_dir)
                .unwrap_or(false);
            if same_name && same_dir {
                return Some(pid.as_u32());
            }
        }
    }

    None
}

/// Send a RakNet Unconnected Ping (0x01) and wait for any response.
/// Only meaningful for `transport=raknet`.
pub async fn send_raknet_ping(host: &str, port: u16) -> Result<bool> {
    let addr = format!("{}:{}", host, port);
    let socket = UdpSocket::bind("0.0.0.0:0").await?;

    let mut packet = Vec::with_capacity(33);
    packet.push(0x01);
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    packet.extend_from_slice(&timestamp.to_be_bytes());
    packet.extend_from_slice(&RAKNET_MAGIC);
    packet.extend_from_slice(&0x0123_4567_89AB_CDEFi64.to_be_bytes());

    socket.send_to(&packet, addr.as_str()).await?;

    let mut buf = [0u8; 2048];
    match tokio::time::timeout(Duration::from_secs(2), socket.recv_from(&mut buf)).await {
        Ok(Ok(_)) => Ok(true),
        _ => Ok(false),
    }
}

fn build_error_hint(status: &ServerStatus) -> Option<String> {
    if status.server_state != "Caído" {
        return None;
    }

    let text = status.last_lines.join("\n").to_lowercase();

    if text.contains("address already in use")
        || text.contains("failed to bind")
        || text.contains("bind failed")
        || text.contains("unable to bind")
    {
        return Some(
            "El puerto del servidor ya está en uso. Cambia server-port o cierra el otro proceso."
                .to_string(),
        );
    }
    if text.contains("level-name")
        || text.contains("failed to open world")
        || (text.contains("world") && text.contains("not found"))
    {
        return Some(
            "No se pudo abrir el mundo configurado (level-name). Revisa que exista en worlds/."
                .to_string(),
        );
    }
    if text.contains("permission denied") || text.contains("access is denied") {
        return Some(
            "Permiso denegado. Revisa los permisos de la carpeta del servidor.".to_string(),
        );
    }
    if text.contains("out of memory") || text.contains("not enough memory") {
        return Some("El sistema se quedó sin memoria para cargar el servidor.".to_string());
    }
    if let Some(code) = status.exit_code {
        if code != 0 {
            return Some(format!(
                "El servidor terminó inesperadamente (código {}). Revisa las últimas líneas del log.",
                code
            ));
        }
    }

    Some("El servidor se detuvo antes de completar el arranque. Revisa las últimas líneas del log.".to_string())
}

fn push_recent_line(h: &Handles, line: &str) {
    let mut last_lines = h.last_lines.lock().unwrap();
    if last_lines.len() >= MAX_LOG_LINES {
        last_lines.pop_front();
    }
    last_lines.push_back(line.to_string());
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
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: level.to_string(),
            source: source.to_string(),
            message: message.to_string(),
            raw_line: Some(message.to_string()),
        },
    );
}
