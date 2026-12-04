use crate::database::{get_playit_config, get_server_config};
use crate::models::{ConsoleLog, PlayitStatus, TunnelInfo};
use anyhow::Result;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command as TokioCommand;

const MAX_PLAYIT_LOG_LINES: usize = 40;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone)]
struct Handles {
    pid: Arc<Mutex<Option<u32>>>,
    start_time: Arc<Mutex<Option<chrono::DateTime<chrono::Utc>>>>,
    tunnel_state: Arc<Mutex<String>>,
    claim_link: Arc<Mutex<Option<String>>>,
    last_lines: Arc<Mutex<VecDeque<String>>>,
    agent_linked: Arc<Mutex<bool>>,
    tunnel_connected: Arc<Mutex<bool>>,
    agent_id: Arc<Mutex<Option<String>>>,
    tunnel_count: Arc<Mutex<u32>>,
    public_address: Arc<Mutex<Option<String>>>,
    stop_requested: Arc<Mutex<bool>>,
}

pub struct PlayitProcessState {
    pub pid: Arc<Mutex<Option<u32>>>,
    pub start_time: Arc<Mutex<Option<chrono::DateTime<chrono::Utc>>>>,
    pub tunnel_state: Arc<Mutex<String>>,
    pub claim_link: Arc<Mutex<Option<String>>>,
    pub last_lines: Arc<Mutex<VecDeque<String>>>,
    pub agent_linked: Arc<Mutex<bool>>,
    pub tunnel_connected: Arc<Mutex<bool>>,
    pub agent_id: Arc<Mutex<Option<String>>>,
    pub tunnel_count: Arc<Mutex<u32>>,
    pub public_address: Arc<Mutex<Option<String>>>,
    pub stop_requested: Arc<Mutex<bool>>,
}

impl Default for PlayitProcessState {
    fn default() -> Self {
        Self {
            pid: Arc::new(Mutex::new(None)),
            start_time: Arc::new(Mutex::new(None)),
            tunnel_state: Arc::new(Mutex::new("No detectado".to_string())),
            claim_link: Arc::new(Mutex::new(None)),
            last_lines: Arc::new(Mutex::new(VecDeque::new())),
            agent_linked: Arc::new(Mutex::new(false)),
            tunnel_connected: Arc::new(Mutex::new(false)),
            agent_id: Arc::new(Mutex::new(None)),
            tunnel_count: Arc::new(Mutex::new(0)),
            public_address: Arc::new(Mutex::new(None)),
            stop_requested: Arc::new(Mutex::new(false)),
        }
    }
}

impl PlayitProcessState {
    fn handles(&self) -> Handles {
        Handles {
            pid: self.pid.clone(),
            start_time: self.start_time.clone(),
            tunnel_state: self.tunnel_state.clone(),
            claim_link: self.claim_link.clone(),
            last_lines: self.last_lines.clone(),
            agent_linked: self.agent_linked.clone(),
            tunnel_connected: self.tunnel_connected.clone(),
            agent_id: self.agent_id.clone(),
            tunnel_count: self.tunnel_count.clone(),
            public_address: self.public_address.clone(),
            stop_requested: self.stop_requested.clone(),
        }
    }
}

/// Locate a playit executable without assuming its exact name.
pub fn find_playit_executable(dir: &Path) -> Option<PathBuf> {
    let candidates = [
        dir.to_path_buf(),
        dir.join("tools"),
        dir.join("tools").join("playit"),
    ];

    for folder in candidates {
        if !folder.exists() {
            continue;
        }
        let direct = folder.join("playit.exe");
        if direct.exists() {
            return Some(direct);
        }
        if let Ok(entries) = std::fs::read_dir(&folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if name.starts_with("playit") && name.ends_with(".exe") {
                    return Some(path);
                }
            }
        }
    }

    None
}

fn configured_playit_path(app_handle: &AppHandle) -> String {
    let playit = get_playit_config(app_handle).ok();
    let server = get_server_config(app_handle).ok();

    if let Some(playit) = playit.as_ref() {
        if !playit.executable_path.trim().is_empty() {
            return playit.executable_path.clone();
        }
    }
    if let Some(server) = server.as_ref() {
        if !server.playit_path.trim().is_empty() {
            return server.playit_path.clone();
        }
        if !server.server_path.trim().is_empty() {
            if let Some(found) = find_playit_executable(Path::new(&server.server_path)) {
                return found.to_string_lossy().to_string();
            }
        }
    }
    String::new()
}

fn playit_supports_stdout(executable: &Path) -> bool {
    let mut cmd = std::process::Command::new(executable);
    cmd.arg("--help")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    match cmd.output() {
        Ok(output) => {
            let text = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            text.contains("--stdout") || text.contains("-s,")
        }
        Err(_) => false,
    }
}

#[tauri::command]
pub async fn get_playit_status(
    app_handle: AppHandle,
    state: State<'_, PlayitProcessState>,
) -> Result<PlayitStatus, String> {
    let config = get_playit_config(&app_handle).map_err(|e| e.to_string())?;
    let configured = configured_playit_path(&app_handle);
    let executable_detected = !configured.trim().is_empty() && Path::new(&configured).exists();

    let pid = *state.pid.lock().unwrap();
    let process_started = pid
        .map(crate::server::is_process_running_sysinfo)
        .unwrap_or(false);

    let agent_linked = process_started && *state.agent_linked.lock().unwrap();
    let tunnel_connected = process_started && *state.tunnel_connected.lock().unwrap();
    let tunnel_count = *state.tunnel_count.lock().unwrap();
    let agent_id = state.agent_id.lock().unwrap().clone();
    let public_address = state.public_address.lock().unwrap().clone();
    let claim_link = state.claim_link.lock().unwrap().clone();

    let tunnel_info = public_address.as_ref().map(|address| {
        let (host, port) = split_host_port(address);
        TunnelInfo {
            tunnel_id: host,
            port,
            protocol: config.tunnel_protocol.clone().unwrap_or_default(),
            address: address.clone(),
            is_active: tunnel_connected,
        }
    });

    let runtime_state = state.tunnel_state.lock().unwrap().clone();
    let tunnel_state = if !executable_detected {
        "No detectado".to_string()
    } else if !process_started {
        "Detenido".to_string()
    } else {
        runtime_state
    };

    let uptime = if process_started {
        state
            .start_time
            .lock()
            .unwrap()
            .map(|start| format_uptime(chrono::Utc::now() - start))
    } else {
        None
    };

    Ok(PlayitStatus {
        is_running: process_started,
        pid,
        is_authenticated: agent_linked,
        tunnel_info,
        uptime,
        tunnel_state,
        claim_link,
        last_lines: state.last_lines.lock().unwrap().iter().cloned().collect(),
        executable_detected,
        process_started,
        agent_linked,
        tunnel_connected,
        agent_id,
        tunnel_count,
        public_address,
    })
}

#[tauri::command]
pub async fn start_playit(
    app_handle: AppHandle,
    state: State<'_, PlayitProcessState>,
) -> Result<PlayitStatus, String> {
    let configured = configured_playit_path(&app_handle);
    if configured.trim().is_empty() {
        return Err("Ruta del ejecutable de Playit no configurada".to_string());
    }

    let executable = dunce::simplified(&PathBuf::from(&configured)).to_path_buf();
    if !executable.exists() {
        return Err(format!(
            "Ejecutable de Playit no encontrado: {}",
            executable.display()
        ));
    }

    let pid = *state.pid.lock().unwrap();
    if let Some(pid) = pid {
        if crate::server::is_process_running_sysinfo(pid) {
            return Err("Playit ya está en ejecución".to_string());
        }
    }

    if let Some(existing) = find_existing_playit_process(&executable) {
        return Err(format!(
            "Ya hay un proceso de Playit en ejecución (PID {}). No se iniciará otra copia.",
            existing
        ));
    }

    let supports_stdout = playit_supports_stdout(&executable);

    *state.tunnel_state.lock().unwrap() = "Proceso iniciado".to_string();
    *state.claim_link.lock().unwrap() = None;
    *state.agent_linked.lock().unwrap() = false;
    *state.tunnel_connected.lock().unwrap() = false;
    *state.agent_id.lock().unwrap() = None;
    *state.tunnel_count.lock().unwrap() = 0;
    *state.public_address.lock().unwrap() = None;
    *state.stop_requested.lock().unwrap() = false;
    state.last_lines.lock().unwrap().clear();

    log_to_console(
        &app_handle,
        "system",
        "info",
        &format!("Iniciando Playit: {}", executable.display()),
    );

    let mut cmd = TokioCommand::new(&executable);
    if supports_stdout {
        cmd.arg("--stdout");
    }
    cmd.current_dir(executable.parent().unwrap_or_else(|| Path::new(".")))
        .stdin(Stdio::null())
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
            *state.tunnel_state.lock().unwrap() = "Error al iniciar".to_string();
            let msg = format!("No se pudo iniciar Playit: {}", e);
            log_to_console(&app_handle, "system", "error", &msg);
            return Err(msg);
        }
    };

    let pid = child.id().unwrap_or(0);
    *state.pid.lock().unwrap() = Some(pid);
    *state.start_time.lock().unwrap() = Some(chrono::Utc::now());

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let handles = state.handles();

    log_to_console(
        &app_handle,
        "system",
        "info",
        &format!("Playit lanzado con PID {}", pid),
    );

    if let Some(stdout) = stdout {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                push_recent_line(&h, &line);
                let _ = app.emit("playit-log", line.clone());
                log_to_console(&app, "output", "playit", &line);
                parse_playit_line(&h, &line);
            }
        });
    }

    if let Some(stderr) = stderr {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                push_recent_line(&h, &line);
                let _ = app.emit("playit-log", line.clone());
                log_to_console(&app, "error", "playit", &line);
                parse_playit_line(&h, &line);
            }
        });
    }

    {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            let code = match child.wait().await {
                Ok(status) => status.code().unwrap_or(-1),
                Err(_) => -1,
            };
            let stopping = *h.stop_requested.lock().unwrap();

            *h.pid.lock().unwrap() = None;
            *h.start_time.lock().unwrap() = None;
            *h.agent_linked.lock().unwrap() = false;
            *h.tunnel_connected.lock().unwrap() = false;
            *h.tunnel_state.lock().unwrap() = if stopping {
                "Detenido".to_string()
            } else {
                "Proceso terminado".to_string()
            };

            let _ = app.emit(
                "playit-exited",
                serde_json::json!({ "code": code, "stopping": stopping }),
            );
            let _ = app.emit("playit-stopped", ());

            if !stopping {
                log_to_console(
                    &app,
                    "system",
                    "error",
                    &format!("Playit terminó de forma inesperada (código {}).", code),
                );
            }
        });
    }

    get_playit_status(app_handle, state).await
}

#[tauri::command]
pub async fn stop_playit(
    app_handle: AppHandle,
    state: State<'_, PlayitProcessState>,
) -> Result<PlayitStatus, String> {
    let pid = *state.pid.lock().unwrap();

    if let Some(pid) = pid {
        if crate::server::is_process_running_sysinfo(pid) {
            *state.stop_requested.lock().unwrap() = true;
            *state.tunnel_state.lock().unwrap() = "Deteniéndose".to_string();

            let mut sys = sysinfo::System::new();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            if let Some(process) = sys.process(sysinfo::Pid::from_u32(pid)) {
                let _ = process.kill();
            }

            let start = std::time::Instant::now();
            while start.elapsed() < Duration::from_secs(5)
                && crate::server::is_process_running_sysinfo(pid)
            {
                tokio::time::sleep(Duration::from_millis(300)).await;
            }

            if crate::server::is_process_running_sysinfo(pid) {
                kill_taskkill(pid);
            }

            if !crate::server::is_process_running_sysinfo(pid) {
                *state.pid.lock().unwrap() = None;
                *state.start_time.lock().unwrap() = None;
                *state.agent_linked.lock().unwrap() = false;
                *state.tunnel_connected.lock().unwrap() = false;
                *state.tunnel_state.lock().unwrap() = "Detenido".to_string();
            }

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
    let found = find_playit_executable(&server_dir);
    let path = found
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut config_exists = false;
    let mut is_authenticated = false;

    let config_paths = [
        server_dir.join("tools").join("playit").join("config.yaml"),
        server_dir.join("tools").join("playit").join(".playit"),
        server_dir.join("config.yaml"),
        server_dir.join(".playit"),
        dirs::data_local_dir()
            .unwrap_or_default()
            .join("playit_gg")
            .join("playit.toml"),
        crate::utils::get_local_app_data()
            .join("playit")
            .join("config.yaml"),
    ];

    for config_path in &config_paths {
        if config_path.exists() {
            config_exists = true;
            if let Ok(content) = std::fs::read_to_string(config_path) {
                if content.contains("secret_key")
                    || content.contains("auth")
                    || content.contains("token")
                {
                    is_authenticated = true;
                    break;
                }
            }
        }
    }

    // Keep the app handle referenced so the signature stays stable.
    let _ = &app_handle;

    Ok(PlayitDetectionResult {
        found: found.is_some(),
        path,
        is_authenticated,
        config_exists,
    })
}

#[tauri::command]
pub async fn get_tunnel_info(
    app_handle: AppHandle,
    state: State<'_, PlayitProcessState>,
) -> Result<Option<TunnelInfo>, String> {
    let config = get_playit_config(&app_handle).map_err(|e| e.to_string())?;
    let address = state.public_address.lock().unwrap().clone();
    let connected = *state.tunnel_connected.lock().unwrap();

    Ok(address.map(|address| {
        let (host, port) = split_host_port(&address);
        TunnelInfo {
            tunnel_id: host,
            port,
            protocol: config.tunnel_protocol.clone().unwrap_or_default(),
            address,
            is_active: connected,
        }
    }))
}

#[derive(serde::Serialize)]
pub struct PlayitDetectionResult {
    pub found: bool,
    pub path: String,
    pub is_authenticated: bool,
    pub config_exists: bool,
}

fn split_host_port(address: &str) -> (String, u16) {
    if let Some((host, port)) = address.rsplit_once(':') {
        (host.to_string(), port.parse::<u16>().unwrap_or(0))
    } else {
        (address.to_string(), 0)
    }
}

fn extract_url(line: &str) -> Option<String> {
    let lower = line.to_lowercase();
    let start = lower.find("https://").or_else(|| lower.find("http://"))?;
    let rest = &line[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ')' || c == '>')
        .unwrap_or(rest.len());
    let url = rest[..end].trim();
    if url.is_empty() {
        None
    } else {
        Some(url.to_string())
    }
}

fn extract_public_address(line: &str) -> Option<String> {
    let lower = line.to_lowercase();
    let idx = lower.find(".playit.gg")?;
    let bytes = line.as_bytes();
    let mut start = idx;
    while start > 0 {
        let c = bytes[start - 1];
        if c.is_ascii_alphanumeric() || c == b'-' || c == b'.' || c == b'_' {
            start -= 1;
        } else {
            break;
        }
    }
    if start == idx {
        return None;
    }
    let mut end = idx + ".playit.gg".len();
    if end < bytes.len() && bytes[end] == b':' {
        let mut probe = end + 1;
        while probe < bytes.len() && bytes[probe].is_ascii_digit() {
            probe += 1;
        }
        if probe > end + 1 {
            end = probe;
        }
    }
    Some(line[start..end].to_string())
}

fn parse_playit_line(h: &Handles, line: &str) {
    let lower = line.to_lowercase();

    if lower.contains("claim") {
        if let Some(url) = extract_url(line) {
            if url.to_lowercase().contains("playit.gg") {
                *h.claim_link.lock().unwrap() = Some(url);
                *h.tunnel_state.lock().unwrap() = "Requiere vinculación".to_string();
            }
        }
    }

    if let Some(idx) = line.find("agent_id=") {
        let rest = &line[idx + "agent_id=".len()..];
        let value = rest
            .split(|c: char| c.is_whitespace() || c == ',' || c == '"')
            .next()
            .unwrap_or("");
        if !value.is_empty() {
            *h.agent_id.lock().unwrap() = Some(value.to_string());
        }
    }

    if let Some(idx) = line.find("tunnel_count=") {
        let rest = &line[idx + "tunnel_count=".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(count) = digits.parse::<u32>() {
            *h.tunnel_count.lock().unwrap() = count;
            if count > 0 {
                *h.tunnel_connected.lock().unwrap() = true;
            }
        }
    }

    if lower.contains("account_status=")
        && (lower.contains("verified") || lower.contains("claimed"))
    {
        *h.agent_linked.lock().unwrap() = true;
    }

    if lower.contains("playit connected")
        || lower.contains("agent connected")
        || lower.contains("signed in")
    {
        *h.agent_linked.lock().unwrap() = true;
    }

    if let Some(address) = extract_public_address(line) {
        *h.public_address.lock().unwrap() = Some(address);
        *h.tunnel_connected.lock().unwrap() = true;
    }

    if lower.contains("tunnel disconnected")
        || lower.contains("tunnel closed")
        || lower.contains("agent disconnected")
    {
        *h.tunnel_connected.lock().unwrap() = false;
    }

    if h.claim_link.lock().unwrap().is_some() {
        return;
    }

    let linked = *h.agent_linked.lock().unwrap();
    let connected = *h.tunnel_connected.lock().unwrap();
    let next_state = if connected {
        "Túnel conectado"
    } else if linked {
        "Agente vinculado"
    } else {
        "Proceso iniciado"
    };
    *h.tunnel_state.lock().unwrap() = next_state.to_string();
}

fn find_existing_playit_process(executable: &Path) -> Option<u32> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let target_name = executable
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let target = executable
        .canonicalize()
        .unwrap_or_else(|_| executable.to_path_buf());

    for (pid, process) in sys.processes() {
        if process.name().to_string_lossy().to_lowercase() != target_name {
            continue;
        }
        if let Some(exe) = process.exe() {
            let exe_canonical = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
            if exe_canonical == target {
                return Some(pid.as_u32());
            }
        }
    }

    None
}

fn kill_taskkill(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .output();
    }
}

fn push_recent_line(h: &Handles, line: &str) {
    let mut last_lines = h.last_lines.lock().unwrap();
    if last_lines.len() >= MAX_PLAYIT_LOG_LINES {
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
