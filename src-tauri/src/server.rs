use crate::database::get_server_config;
use crate::models::{ConsoleLog, PlayerInfo, ServerStatus};
use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UdpSocket;
use tokio::process::Command as TokioCommand;

// Maximum number of recent log lines to keep (used to explain crashes)
const MAX_LOG_LINES: usize = 30;

// Bedrock can take a while on the first world load. No "En ejecución" until "Server started."
const SERVER_START_TIMEOUT_SECS: u64 = 15;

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
    last_error: Arc<Mutex<Option<String>>>,
    server_started: Arc<Mutex<bool>>,
    last_lines: Arc<Mutex<VecDeque<String>>>,
    /// Monotonic counter of lines appended to `last_lines`. Let commands wait
    /// for fresh output without confusing it with older lines.
    output_seq: Arc<AtomicU64>,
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
    pub last_error: Arc<Mutex<Option<String>>>,
    pub server_started: Arc<Mutex<bool>>,
    pub last_lines: Arc<Mutex<VecDeque<String>>>,
    pub output_seq: Arc<AtomicU64>,
    pub port: Arc<Mutex<Option<u16>>>,
    pub stop_requested: Arc<Mutex<bool>>,
    pub start_lock: Arc<tokio::sync::Mutex<()>>,
}

impl Default for ServerProcessState {
    fn default() -> Self {
        Self {
            stdin: Arc::new(tokio::sync::Mutex::new(None)),
            pid: Arc::new(Mutex::new(None)),
            start_time: Arc::new(Mutex::new(None)),
            server_state: Arc::new(Mutex::new("Detenido".to_string())),
            exit_code: Arc::new(Mutex::new(None)),
            last_error: Arc::new(Mutex::new(None)),
            server_started: Arc::new(Mutex::new(false)),
            last_lines: Arc::new(Mutex::new(VecDeque::new())),
            output_seq: Arc::new(AtomicU64::new(0)),
            port: Arc::new(Mutex::new(None)),
            stop_requested: Arc::new(Mutex::new(false)),
            start_lock: Arc::new(tokio::sync::Mutex::new(())),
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
            last_error: self.last_error.clone(),
            server_started: self.server_started.clone(),
            last_lines: self.last_lines.clone(),
            output_seq: self.output_seq.clone(),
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
    status.exit_code = *state.exit_code.lock().unwrap();
    status.last_error = state.last_error.lock().unwrap().clone();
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
    status.error_hint = status
        .last_error
        .clone()
        .or_else(|| build_error_hint(&status));

    Ok(status)
}

#[tauri::command]
pub async fn start_server(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<ServerStatus, String> {
    let _start_guard = state.start_lock.clone().lock_owned().await;
    let attempt_started = chrono::Utc::now().to_rfc3339();
    if let Err(error) = append_server_start_log(
        &app_handle,
        &format!("=== START ATTEMPT {} ===", attempt_started),
    )
    .await
    {
        return Err(record_start_error(
            &app_handle,
            &state,
            format!("No se pudo escribir logs/server-start.log: {}", error),
        ));
    }

    {
        let pid = *state.pid.lock().unwrap();
        if let Some(pid) = pid.filter(|pid| is_process_running_sysinfo(*pid)) {
            if let Err(message) = wait_for_server_start(&app_handle, &state, pid).await {
                return Err(message);
            }
            return get_server_status(app_handle, state).await;
        }
    }

    *state.server_state.lock().unwrap() = "Iniciando".to_string();
    *state.exit_code.lock().unwrap() = None;
    *state.last_error.lock().unwrap() = None;
    *state.server_started.lock().unwrap() = false;
    *state.stop_requested.lock().unwrap() = false;
    *state.pid.lock().unwrap() = None;
    *state.start_time.lock().unwrap() = None;
    *state.port.lock().unwrap() = None;
    state.last_lines.lock().unwrap().clear();
    *state.stdin.lock().await = None;

    let config = match get_server_config(&app_handle) {
        Ok(config) => config,
        Err(error) => {
            return Err(record_start_failure(&app_handle, &state, error.to_string()).await);
        }
    };

    let server_dir = dunce::simplified(&PathBuf::from(&config.server_path)).to_path_buf();
    let executable = resolve_executable(&server_dir, &config.server_executable);
    let executable = dunce::simplified(&executable).to_path_buf();
    let context = format!(
        "server_path={}; configured_executable={}; executable={}; args=[]; cwd={}",
        config.server_path,
        config.server_executable,
        executable.display(),
        server_dir.display()
    );
    if let Err(error) = append_server_start_log(&app_handle, &context).await {
        return Err(record_start_error(
            &app_handle,
            &state,
            format!("No se pudo escribir logs/server-start.log: {}", error),
        ));
    }

    if config.server_path.trim().is_empty() {
        return Err(record_start_failure(
            &app_handle,
            &state,
            "Ruta del servidor no configurada".to_string(),
        )
        .await);
    }

    if !server_dir.exists() {
        return Err(record_start_failure(
            &app_handle,
            &state,
            format!(
                "La carpeta del servidor no existe: {}",
                server_dir.display()
            ),
        )
        .await);
    }

    if !executable.exists() {
        return Err(record_start_failure(
            &app_handle,
            &state,
            format!(
                "Ejecutable del servidor no encontrado: {}",
                executable.display()
            ),
        )
        .await);
    }

    let setup = crate::diagnostics::validate_server_setup(
        config.server_path.clone(),
        Some(config.server_executable.clone()),
    )
    .await
    .map_err(|error| error.to_string())?;
    if !setup.valid {
        let problems = setup
            .findings
            .iter()
            .filter(|finding| finding.severity == "error")
            .map(|finding| format!("{}: {}", finding.title, finding.message))
            .collect::<Vec<_>>()
            .join("\n");
        return Err(record_start_failure(
            &app_handle,
            &state,
            format!("La configuración del servidor no es válida:\n{problems}"),
        )
        .await);
    }

    let props = read_server_properties(&server_dir).unwrap_or_default();
    let server_port = props
        .get("server-port")
        .and_then(|p| p.trim().parse::<u16>().ok());
    let level_name = props.get("level-name").cloned().unwrap_or_default();

    // Duplicate protection: same executable, even if it was not started by us.
    if let Some(existing_pid) = find_existing_server_process(&server_dir, &executable) {
        return Err(
            record_start_failure(
                &app_handle,
                &state,
                format!(
                    "Ya hay un proceso del servidor en ejecución (PID {}). No se iniciará una copia duplicada.",
                    existing_pid
                ),
            )
            .await,
        );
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

    *state.port.lock().unwrap() = server_port;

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
            let msg = format!("No se pudo iniciar el servidor: {}", e);
            return Err(record_start_failure(&app_handle, &state, msg).await);
        }
    };

    let pid = match child.id() {
        Some(pid) => pid,
        None => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(record_start_failure(
                &app_handle,
                &state,
                "El proceso se creó, pero Windows no proporcionó un PID verificable.".to_string(),
            )
            .await);
        }
    };
    *state.pid.lock().unwrap() = Some(pid);
    *state.start_time.lock().unwrap() = Some(chrono::Utc::now());
    if let Err(error) = append_server_start_log(&app_handle, &format!("PID={}", pid)).await {
        let exit_code = if child.kill().await.is_ok() {
            child.wait().await.ok().and_then(|status| status.code())
        } else {
            None
        };
        *state.pid.lock().unwrap() = None;
        *state.start_time.lock().unwrap() = None;
        *state.exit_code.lock().unwrap() = exit_code;
        return Err(record_start_error(
            &app_handle,
            &state,
            format!("No se pudo escribir logs/server-start.log: {}", error),
        ));
    }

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
                if let Err(error) = append_server_start_log(&app, &format!("STDOUT {}", line)).await
                {
                    log_to_console(
                        &app,
                        "system",
                        "error",
                        &format!(
                            "No se pudo guardar stdout en logs/server-start.log: {}",
                            error
                        ),
                    );
                }

                if line.contains("Server started.") || line.contains("Server started") {
                    let already = *h.server_started.lock().unwrap();
                    *h.server_started.lock().unwrap() = true;
                    *h.server_state.lock().unwrap() = "En ejecución".to_string();
                    if !already {
                        let _ = app.emit("server-started", ());
                        crate::automation::dispatch_automation_webhook_event(
                            app.clone(),
                            crate::automation::AutomationWebhookEvent::ServerStarted,
                        );
                        if let Err(error) = crate::activity::record_server_started(&app, pid) {
                            log_to_console(
                                &app,
                                "system",
                                "error",
                                &format!("No se pudo registrar el inicio: {error}"),
                            );
                        }
                    }
                }

                if line.contains("Player connected:")
                    || line.contains("Player disconnected:")
                    || line.contains("players online:")
                {
                    let _ = app.emit("server-players-updated", line.clone());
                    if let Err(error) = crate::activity::record_player_log_line(&app, &line) {
                        log_to_console(
                            &app,
                            "system",
                            "error",
                            &format!("No se pudo registrar actividad de jugadores: {error}"),
                        );
                    }
                    if let Some((connected, player_name)) = player_event(&line) {
                        let event = if connected {
                            crate::automation::AutomationWebhookEvent::PlayerConnected {
                                player_name,
                            }
                        } else {
                            crate::automation::AutomationWebhookEvent::PlayerDisconnected {
                                player_name,
                            }
                        };
                        crate::automation::dispatch_automation_webhook_event(app.clone(), event);
                    }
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
                if let Err(error) = append_server_start_log(&app, &format!("STDERR {}", line)).await
                {
                    log_to_console(
                        &app,
                        "system",
                        "error",
                        &format!(
                            "No se pudo guardar stderr en logs/server-start.log: {}",
                            error
                        ),
                    );
                }
            }
        });
    }

    // Monitor: owns the child, captures the exit code, prevents "fake running".
    {
        let h = handles.clone();
        let app = app_handle.clone();
        tokio::spawn(async move {
            let mut last_process_metrics = crate::activity::capture_process_snapshot(pid);
            let (exit_code, exit_error) = loop {
                tokio::select! {
                    status = child.wait() => {
                        break match status {
                            Ok(status) => (status.code().unwrap_or(-1), None),
                            Err(error) => (-1, Some(error.to_string())),
                        };
                    }
                    _ = tokio::time::sleep(Duration::from_secs(1)) => {
                        if let Some(snapshot) = crate::activity::capture_process_snapshot(pid) {
                            last_process_metrics = Some(snapshot);
                        }
                    }
                }
            };

            let was_started = *h.server_started.lock().unwrap();
            let was_stopping = *h.stop_requested.lock().unwrap();
            let recent_lines = h
                .last_lines
                .lock()
                .unwrap()
                .iter()
                .cloned()
                .collect::<Vec<_>>();

            *h.exit_code.lock().unwrap() = Some(exit_code);
            *h.pid.lock().unwrap() = None;
            *h.start_time.lock().unwrap() = None;
            *h.server_started.lock().unwrap() = false;
            *h.stdin.lock().await = None;

            let new_state = if was_stopping { "Detenido" } else { "Caído" };
            *h.server_state.lock().unwrap() = new_state.to_string();
            if !was_stopping && was_started {
                *h.last_error.lock().unwrap() = Some(format!(
                    "El servidor terminó de forma inesperada (código {}). Revisa las últimas líneas del log.",
                    exit_code
                ));
            }
            if let Some(error) = exit_error {
                *h.last_error.lock().unwrap() = Some(format!(
                    "No se pudo leer el código de salida del servidor: {}",
                    error
                ));
            }

            if let Err(error) =
                append_server_start_log(&app, &format!("PROCESS_EXIT_CODE={}", exit_code)).await
            {
                log_to_console(
                    &app,
                    "system",
                    "error",
                    &format!(
                        "No se pudo guardar el código de salida del servidor: {}",
                        error
                    ),
                );
            }
            if let Err(error) = crate::activity::record_server_exited(
                &app,
                pid,
                exit_code,
                was_stopping,
                &recent_lines,
                last_process_metrics,
            ) {
                log_to_console(
                    &app,
                    "system",
                    "error",
                    &format!("No se pudo registrar el cierre/caída del servidor: {error}"),
                );
            }
            if was_stopping || exit_code == 0 {
                crate::automation::dispatch_automation_webhook_event(
                    app.clone(),
                    crate::automation::AutomationWebhookEvent::ServerStopped,
                );
            } else {
                crate::automation::dispatch_automation_webhook_event(
                    app.clone(),
                    crate::automation::AutomationWebhookEvent::ServerCrashed {
                        exit_code: Some(exit_code),
                    },
                );
            }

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
                    &h.last_error.lock().unwrap().clone().unwrap_or_default(),
                );
                sync_auto_playit(&app, false).await;
            }
        });
    }

    if let Err(message) = wait_for_server_start(&app_handle, &state, pid).await {
        return Err(message);
    }

    if let Err(error) = append_server_start_log(&app_handle, "READY=Server started.").await {
        log_to_console(
            &app_handle,
            "system",
            "error",
            &format!("No se pudo guardar la confirmación de arranque: {}", error),
        );
    }

    sync_auto_playit(&app_handle, true).await;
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
            log_to_console(
                &app_handle,
                "system",
                "info",
                "Enviando 'stop' al servidor...",
            );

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
                for _ in 0..20 {
                    if state.exit_code.lock().unwrap().is_some() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                *state.pid.lock().unwrap() = None;
                *state.start_time.lock().unwrap() = None;
                *state.server_started.lock().unwrap() = false;
                *state.stdin.lock().await = None;
                *state.server_state.lock().unwrap() = "Detenido".to_string();
            }

            log_to_console(&app_handle, "system", "info", "Servidor detenido");
        }
    }

    sync_auto_playit(&app_handle, false).await;
    get_server_status(app_handle, state).await
}

async fn sync_auto_playit(app_handle: &AppHandle, start: bool) {
    let auto_start = match get_server_config(app_handle) {
        Ok(config) => config.auto_start_playit,
        Err(error) => {
            log_to_console(
                app_handle,
                "system",
                "error",
                &format!(
                    "No se pudo leer la configuración para sincronizar Playit: {}",
                    error
                ),
            );
            return;
        }
    };
    if !auto_start {
        return;
    }

    let Some(state) = app_handle.try_state::<crate::playit::PlayitProcessState>() else {
        log_to_console(
            app_handle,
            "system",
            "error",
            "No se pudo acceder al estado de Playit para sincronizarlo con el servidor.",
        );
        return;
    };

    let result = if start {
        crate::playit::start_playit(app_handle.clone(), state).await
    } else {
        crate::playit::stop_playit(app_handle.clone(), state).await
    };
    match result {
        Ok(status) if status.is_running == start => {}
        Ok(status) => log_to_console(
            app_handle,
            "system",
            "error",
            &format!(
                "Playit no alcanzó el estado esperado al {}: {} (PID: {}).",
                if start { "iniciar" } else { "detener" },
                status.tunnel_state,
                status.pid.map(|pid| pid.to_string()).unwrap_or_default()
            ),
        ),
        Err(error) => log_to_console(
            app_handle,
            "system",
            "error",
            &format!(
                "No se pudo {} Playit automáticamente: {}",
                if start { "iniciar" } else { "detener" },
                error
            ),
        ),
    }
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

fn record_start_error(
    app_handle: &AppHandle,
    state: &ServerProcessState,
    message: String,
) -> String {
    *state.server_state.lock().unwrap() = "Error".to_string();
    *state.exit_code.lock().unwrap() = None;
    *state.last_error.lock().unwrap() = Some(message.clone());
    *state.server_started.lock().unwrap() = false;
    log_to_console(app_handle, "system", "error", &message);
    message
}

async fn record_start_failure(
    app_handle: &AppHandle,
    state: &ServerProcessState,
    message: String,
) -> String {
    let message = match append_server_start_log(
        app_handle,
        &format!(
            "CHILD_PID=none EXIT_CODE=not-started STDOUT=<none> STDERR=<none> START_FAILURE={}",
            message.replace('\n', " | ")
        ),
    )
    .await
    {
        Ok(()) => message,
        Err(error) => format!(
            "{}\nNo se pudo registrar el fallo en logs/server-start.log: {}",
            message, error
        ),
    };
    let message = record_start_error(app_handle, state, message);
    crate::automation::dispatch_automation_webhook_event(
        app_handle.clone(),
        crate::automation::AutomationWebhookEvent::Alert {
            title: "No se pudo iniciar el servidor".to_string(),
            message: message.clone(),
        },
    );
    message
}

async fn append_server_start_log(app_handle: &AppHandle, entry: &str) -> Result<()> {
    let log_dir = app_handle
        .path()
        .app_data_dir()
        .context("No se pudo resolver el directorio de datos de la aplicación")?
        .join("logs");
    tokio::fs::create_dir_all(&log_dir)
        .await
        .context("No se pudo crear el directorio de logs")?;
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("server-start.log"))
        .await
        .context("No se pudo abrir logs/server-start.log")?;
    let line = format!("[{}] {}\n", chrono::Utc::now().to_rfc3339(), entry);
    file.write_all(line.as_bytes())
        .await
        .context("No se pudo escribir logs/server-start.log")?;
    file.flush()
        .await
        .context("No se pudo completar la escritura de logs/server-start.log")?;
    Ok(())
}

async fn wait_for_server_start(
    app_handle: &AppHandle,
    state: &ServerProcessState,
    pid: u32,
) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(SERVER_START_TIMEOUT_SECS);

    loop {
        let started = *state.server_started.lock().unwrap();
        let process_alive = is_process_running_sysinfo(pid);
        if started && process_alive {
            return Ok(());
        }

        if !process_alive {
            for _ in 0..10 {
                if state.exit_code.lock().unwrap().is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            let message = startup_failure_message(
                state,
                "El proceso terminó antes de confirmar el arranque con 'Server started.'.",
            );
            *state.server_state.lock().unwrap() = "Caído".to_string();
            *state.last_error.lock().unwrap() = Some(message.clone());
            if let Err(error) = append_server_start_log(
                app_handle,
                &format!("STARTUP_FAILURE={}", message.replace('\n', " | ")),
            )
            .await
            {
                log_to_console(
                    app_handle,
                    "system",
                    "error",
                    &format!("No se pudo guardar el fallo de arranque: {}", error),
                );
            }
            log_to_console(app_handle, "system", "error", &message);
            return Err(message);
        }

        if tokio::time::Instant::now() >= deadline {
            let mut stop_error = None;
            {
                let mut stdin = state.stdin.lock().await;
                if let Some(stdin) = stdin.as_mut() {
                    if let Err(error) = stdin.write_all(b"stop\n").await {
                        stop_error = Some(format!(
                            "No se pudo solicitar la parada tras el timeout: {}",
                            error
                        ));
                    } else if let Err(error) = stdin.flush().await {
                        stop_error = Some(format!(
                            "No se pudo enviar la solicitud de parada tras el timeout: {}",
                            error
                        ));
                    }
                }
            }

            for _ in 0..20 {
                if !is_process_running_sysinfo(pid) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if is_process_running_sysinfo(pid) {
                force_kill_pid(pid);
            }
            for _ in 0..20 {
                if !is_process_running_sysinfo(pid) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }

            let mut message = startup_failure_message(
                state,
                &format!(
                    "El servidor no mostró 'Server started.' en {} segundos.",
                    SERVER_START_TIMEOUT_SECS
                ),
            );
            if let Some(error) = stop_error {
                message.push_str(&format!("\n{}", error));
            }
            let process_alive = is_process_running_sysinfo(pid);
            *state.server_state.lock().unwrap() = if process_alive {
                "Error".to_string()
            } else {
                "Caído".to_string()
            };
            *state.last_error.lock().unwrap() = Some(message.clone());

            if let Err(error) = append_server_start_log(
                app_handle,
                &format!("STARTUP_TIMEOUT={}", message.replace('\n', " | ")),
            )
            .await
            {
                log_to_console(
                    app_handle,
                    "system",
                    "error",
                    &format!("No se pudo guardar el timeout de arranque: {}", error),
                );
            }
            log_to_console(app_handle, "system", "error", &message);
            return Err(message);
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn startup_failure_message(state: &ServerProcessState, reason: &str) -> String {
    let exit_code = state
        .exit_code
        .lock()
        .unwrap()
        .map(|code| code.to_string())
        .unwrap_or_else(|| "no disponible".to_string());
    let lines: Vec<String> = state.last_lines.lock().unwrap().iter().cloned().collect();
    let recent_output = if lines.is_empty() {
        "No se capturó salida del proceso.".to_string()
    } else {
        lines.join("\n")
    };
    format!(
        "{}\nCódigo de salida: {}\nÚltimas {} líneas:\n{}",
        reason,
        exit_code,
        lines.len(),
        recent_output
    )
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
pub(crate) fn find_existing_server_process(server_dir: &Path, executable: &Path) -> Option<u32> {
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

// ----------------------------------------------------------------- player commands

#[tauri::command]
pub async fn kick_player(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    player_name: String,
) -> Result<bool, String> {
    let name = player_name.trim();
    if name.is_empty() {
        return Err("Nombre de jugador vacío".to_string());
    }
    if name.contains('\n') || name.contains('\r') || name.contains(';') || name.contains('&') {
        return Err("Nombre de jugador no válido".to_string());
    }

    let pid = *state.pid.lock().unwrap();
    if pid
        .map(|p| !crate::server::is_process_running_sysinfo(p))
        .unwrap_or(true)
    {
        return Err("El servidor no está en ejecución".to_string());
    }

    let command = format!("kick {}", name);
    {
        let mut guard = state.stdin.lock().await;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| "El stdin del servidor no está disponible".to_string())?;
        stdin
            .write_all(format!("{}\n", command).as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
    }

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "command".to_string(),
            source: "server".to_string(),
            message: format!("> {}", command),
            raw_line: Some(command.clone()),
        },
    );

    Ok(true)
}

async fn change_player_permission(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    player_name: String,
    permission: &str,
) -> Result<bool, String> {
    let name = player_name.trim();
    if name.is_empty() {
        return Err("Nombre de jugador vacío".to_string());
    }
    if name.contains('\n') || name.contains('\r') || name.contains(';') || name.contains('&') {
        return Err("Nombre de jugador no válido".to_string());
    }

    let pid = *state.pid.lock().unwrap();
    if pid
        .map(|p| !crate::server::is_process_running_sysinfo(p))
        .unwrap_or(true)
    {
        return Err("El servidor no está en ejecución".to_string());
    }

    let command = format!("{} {}", permission, name);
    {
        let mut guard = state.stdin.lock().await;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| "El stdin del servidor no está disponible".to_string())?;
        stdin
            .write_all(format!("{}\n", command).as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
    }

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "command".to_string(),
            source: "server".to_string(),
            message: format!("> {}", command),
            raw_line: Some(command.clone()),
        },
    );

    Ok(true)
}

#[tauri::command]
pub async fn op_player(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    player_name: String,
) -> Result<bool, String> {
    change_player_permission(app_handle, state, player_name, "operator").await
}

#[tauri::command]
pub async fn deop_player(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    player_name: String,
) -> Result<bool, String> {
    change_player_permission(app_handle, state, player_name, "member").await
}

async fn manage_allowlist(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    subcommand: &str,
    player_name: String,
) -> Result<bool, String> {
    let pid = *state.pid.lock().unwrap();
    if pid
        .map(|p| !crate::server::is_process_running_sysinfo(p))
        .unwrap_or(true)
    {
        return Err("El servidor no está en ejecución".to_string());
    }

    let command = if subcommand == "list" || subcommand == "reload" {
        format!("allowlist {}", subcommand)
    } else {
        let name = player_name.trim();
        if name.is_empty() {
            return Err("Nombre de jugador vacío".to_string());
        }
        if name.contains('\n') || name.contains('\r') || name.contains(';') || name.contains('&') {
            return Err("Nombre de jugador no válido".to_string());
        }
        format!("allowlist {} {}", subcommand, name)
    };

    {
        let mut guard = state.stdin.lock().await;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| "El stdin del servidor no está disponible".to_string())?;
        stdin
            .write_all(format!("{}\n", command).as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
    }

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "command".to_string(),
            source: "server".to_string(),
            message: format!("> {}", command),
            raw_line: Some(command.clone()),
        },
    );

    Ok(true)
}

#[tauri::command]
pub async fn allowlist_add(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    player_name: String,
) -> Result<bool, String> {
    manage_allowlist(app_handle, state, "add", player_name).await
}

#[tauri::command]
pub async fn allowlist_remove(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
    player_name: String,
) -> Result<bool, String> {
    manage_allowlist(app_handle, state, "remove", player_name).await
}

#[tauri::command]
pub async fn allowlist_list(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<Vec<String>, String> {
    let state_clone = state.clone();
    manage_allowlist(app_handle, state_clone, "list", String::new()).await?;
    let lines = state.last_lines.lock().unwrap();
    let mut players = Vec::new();
    for line in lines.iter().rev() {
        let lower = line.to_lowercase();
        if lower.contains("allowlist") {
            if let Some(rest) = line.split(':').nth(1) {
                for name in rest.split(',') {
                    let name = name.trim();
                    if !name.is_empty() {
                        players.push(name.to_string());
                    }
                }
            }
        }
    }
    Ok(players)
}

#[tauri::command]
pub async fn allowlist_reload(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<bool, String> {
    manage_allowlist(app_handle, state, "reload", String::new()).await
}

#[tauri::command]
pub async fn blocklist_add(app_handle: AppHandle, player_name: String) -> Result<bool, String> {
    let name = player_name.trim();
    if name.is_empty() {
        return Err("Nombre de jugador vacío".to_string());
    }
    if name.contains('\n') || name.contains('\r') {
        return Err("Nombre no válido".to_string());
    }

    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;
    if config.server_path.trim().is_empty() {
        return Err("Configura la carpeta del servidor".to_string());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let blocklist_path = server_dir.join("config").join("blocklist.json");

    let mut blocked: Vec<String> = Vec::new();
    if blocklist_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&blocklist_path) {
            if let Ok(arr) = serde_json::from_str::<Vec<String>>(&content) {
                blocked = arr;
            }
        }
    }

    if blocked.iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return Ok(true);
    }
    blocked.push(name.to_string());

    if let Some(parent) = blocklist_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let temp = blocklist_path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_string_pretty(&blocked).unwrap())
        .map_err(|e| e.to_string())?;
    std::fs::rename(&temp, &blocklist_path).map_err(|e| e.to_string())?;

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "info".to_string(),
            source: "system".to_string(),
            message: format!("Jugador añadido a la lista de bloqueo: {}", name),
            raw_line: Some(name.to_string()),
        },
    );

    Ok(true)
}

#[tauri::command]
pub async fn blocklist_remove(app_handle: AppHandle, player_name: String) -> Result<bool, String> {
    let name = player_name.trim();
    if name.is_empty() {
        return Err("Nombre de jugador vacío".to_string());
    }

    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;
    if config.server_path.trim().is_empty() {
        return Err("Configura la carpeta del servidor".to_string());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let blocklist_path = server_dir.join("config").join("blocklist.json");

    if !blocklist_path.exists() {
        return Ok(true);
    }

    let mut blocked: Vec<String> = Vec::new();
    if let Ok(content) = std::fs::read_to_string(&blocklist_path) {
        if let Ok(arr) = serde_json::from_str::<Vec<String>>(&content) {
            blocked = arr;
        }
    }

    blocked.retain(|n| !n.eq_ignore_ascii_case(name));

    let temp = blocklist_path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_string_pretty(&blocked).unwrap())
        .map_err(|e| e.to_string())?;
    std::fs::rename(&temp, &blocklist_path).map_err(|e| e.to_string())?;

    Ok(true)
}

#[tauri::command]
pub async fn save_hold(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<bool, String> {
    let pid = *state.pid.lock().unwrap();
    if pid
        .map(|p| !crate::server::is_process_running_sysinfo(p))
        .unwrap_or(true)
    {
        return Err("El servidor no está en ejecución".to_string());
    }

    let command = "save hold";
    {
        let mut guard = state.stdin.lock().await;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| "El stdin del servidor no está disponible".to_string())?;
        stdin
            .write_all(format!("{}\n", command).as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
    }

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "command".to_string(),
            source: "server".to_string(),
            message: format!("> {}", command),
            raw_line: Some(command.to_string()),
        },
    );

    Ok(true)
}

#[tauri::command]
pub async fn save_query(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<bool, String> {
    let pid = *state.pid.lock().unwrap();
    if pid
        .map(|p| !crate::server::is_process_running_sysinfo(p))
        .unwrap_or(true)
    {
        return Err("El servidor no está en ejecución".to_string());
    }

    let mut attempts = 0;
    let max_attempts = 60;

    while attempts < max_attempts {
        attempts += 1;
        tokio::time::sleep(Duration::from_millis(500)).await;

        let lines = state.last_lines.lock().unwrap();
        for line in lines.iter() {
            if line.contains("save hold complete") || line.contains("save successful") {
                drop(lines);
                let _ = crate::database::add_console_log(
                    &app_handle,
                    &ConsoleLog {
                        id: 0,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        level: "info".to_string(),
                        source: "server".to_string(),
                        message: "save query: world guardado correctamente".to_string(),
                        raw_line: Some("save query complete".to_string()),
                    },
                );
                return Ok(true);
            }
        }
    }

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "warn".to_string(),
            source: "server".to_string(),
            message: "save query: timeout esperando hold completo".to_string(),
            raw_line: Some("save query timeout".to_string()),
        },
    );

    Ok(true)
}

#[tauri::command]
pub async fn save_resume(
    app_handle: AppHandle,
    state: State<'_, ServerProcessState>,
) -> Result<bool, String> {
    let pid = *state.pid.lock().unwrap();
    if pid
        .map(|p| !crate::server::is_process_running_sysinfo(p))
        .unwrap_or(true)
    {
        return Err("El servidor no está en ejecución".to_string());
    }

    let command = "save resume";
    {
        let mut guard = state.stdin.lock().await;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| "El stdin del servidor no está disponible".to_string())?;
        stdin
            .write_all(format!("{}\n", command).as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
    }

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "command".to_string(),
            source: "server".to_string(),
            message: format!("> {}", command),
            raw_line: Some(command.to_string()),
        },
    );

    let _ = crate::database::add_console_log(
        &app_handle,
        &ConsoleLog {
            id: 0,
            timestamp: chrono::Utc::now().to_rfc3339(),
            level: "info".to_string(),
            source: "system".to_string(),
            message: "save resume ejecutado (puede tardar unos segundos)".to_string(),
            raw_line: Some(command.to_string()),
        },
    );

    Ok(true)
}

#[tauri::command]
pub async fn blocklist_list(app_handle: AppHandle) -> Result<Vec<String>, String> {
    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;
    if config.server_path.trim().is_empty() {
        return Ok(Vec::new());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let blocklist_path = server_dir.join("config").join("blocklist.json");

    if !blocklist_path.exists() {
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(&blocklist_path).map_err(|e| e.to_string())?;
    let blocked: Vec<String> = serde_json::from_str(&content).unwrap_or_default();
    Ok(blocked)
}

#[tauri::command]
pub async fn get_connected_players(
    state: State<'_, ServerProcessState>,
) -> Result<Vec<PlayerInfo>, String> {
    let lines = state.last_lines.lock().unwrap();
    Ok(parse_connected_players(lines.iter().map(String::as_str)))
}

fn parse_connected_players<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<PlayerInfo> {
    let mut connected: std::collections::HashMap<String, PlayerInfo> =
        std::collections::HashMap::new();

    for line in lines {
        if let Some((_, rest)) = line.split_once("Player connected: ") {
            let parts: Vec<&str> = rest.split(',').collect();
            let name = parts.first().unwrap_or(&"").trim().to_string();
            let xuid = parts
                .iter()
                .find_map(|part| {
                    let (key, value) = part.split_once(':')?;
                    key.trim()
                        .eq_ignore_ascii_case("xuid")
                        .then(|| value.trim().to_string())
                })
                .filter(|v| !v.is_empty());

            if !name.is_empty() {
                connected.insert(
                    name.clone(),
                    PlayerInfo {
                        name,
                        uuid: None,
                        xuid,
                        platform: None,
                        connected_at: chrono::Utc::now().to_rfc3339(),
                        ping: None,
                    },
                );
            }
        } else if let Some((_, rest)) = line.split_once("Player disconnected: ") {
            let name = rest.split(',').next().unwrap_or("").trim();
            connected.remove(name);
        }
    }

    let mut players: Vec<PlayerInfo> = connected.into_values().collect();
    players.sort_by(|left, right| left.name.cmp(&right.name));
    players
}

fn player_event(line: &str) -> Option<(bool, String)> {
    let (connected, rest) = line
        .split_once("Player connected: ")
        .map(|(_, rest)| (true, rest))
        .or_else(|| {
            line.split_once("Player disconnected: ")
                .map(|(_, rest)| (false, rest))
        })?;
    let name = rest.split(',').next()?.trim();
    (!name.is_empty()).then(|| (connected, name.to_string()))
}

fn build_error_hint(status: &ServerStatus) -> Option<String> {
    if status.server_state != "Caído" && status.server_state != "Error" {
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

    Some(
        "El servidor se detuvo antes de completar el arranque. Revisa las últimas líneas del log."
            .to_string(),
    )
}

fn push_recent_line(h: &Handles, line: &str) {
    let mut last_lines = h.last_lines.lock().unwrap();
    if last_lines.len() >= MAX_LOG_LINES {
        last_lines.pop_front();
    }
    last_lines.push_back(line.to_string());
    h.output_seq.fetch_add(1, Ordering::SeqCst);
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

#[cfg(test)]
mod tests {
    use super::parse_connected_players;

    #[test]
    fn parses_example_player_connected_line_and_xuid() {
        let example_lines = ["[2026-01-01 12:00:00 INFO] Player connected: Steve, xuid: 123456789"];

        let players = parse_connected_players(example_lines);

        assert_eq!(players.len(), 1);
        assert_eq!(players[0].name, "Steve");
        assert_eq!(players[0].xuid.as_deref(), Some("123456789"));
    }

    #[test]
    fn removes_player_from_example_disconnected_line_with_xuid() {
        let example_lines = [
            "[2026-01-01 12:00:00 INFO] Player connected: Alex, xuid: 987654321",
            "[2026-01-01 12:01:00 INFO] Player connected: Steve, xuid: 123456789",
            "[2026-01-01 12:02:00 INFO] Player disconnected: Alex, xuid: 987654321",
        ];

        let players = parse_connected_players(example_lines);

        assert_eq!(players.len(), 1);
        assert_eq!(players[0].name, "Steve");
    }
}
