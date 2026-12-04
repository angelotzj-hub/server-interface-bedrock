//! Read-only setup validation and Doctor diagnostics.
//!
//! Integration note: declare `mod diagnostics;` in `lib.rs` and register
//! `diagnostics::validate_server_setup` and `diagnostics::get_doctor_report`
//! in `tauri::generate_handler!`. Frontend payloads:
//! `validate_server_setup({ path: string, executable?: string })` returns
//! `SetupValidation`; `get_doctor_report()` returns `DoctorReport`.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::{ProcessesToUpdate, System};
use tauri::AppHandle;

const REQUIRED_FREE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const BEDROCK_PORTS: [u16; 2] = [19132, 19133];

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticFinding {
    pub id: String,
    pub title: String,
    pub severity: String,
    pub message: String,
    pub safe_action: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetupValidation {
    pub valid: bool,
    pub path: String,
    pub executable_path: Option<String>,
    pub findings: Vec<DiagnosticFinding>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub checked_at: String,
    pub findings: Vec<DiagnosticFinding>,
}

fn finding(
    id: impl Into<String>,
    title: impl Into<String>,
    severity: &str,
    message: impl Into<String>,
    safe_action: Option<&str>,
) -> DiagnosticFinding {
    DiagnosticFinding {
        id: id.into(),
        title: title.into(),
        severity: severity.to_string(),
        message: message.into(),
        safe_action: safe_action.map(str::to_string),
    }
}

#[tauri::command]
pub async fn validate_server_setup(
    path: String,
    executable: Option<String>,
) -> Result<SetupValidation, String> {
    Ok(validate_setup_path(&path, executable.as_deref()))
}

#[tauri::command]
pub async fn get_doctor_report(app_handle: AppHandle) -> Result<DoctorReport, String> {
    let config =
        crate::database::get_server_config(&app_handle).map_err(|error| error.to_string())?;
    let server_path = config.server_path.trim();
    let mut findings =
        validate_setup_path(server_path, Some(config.server_executable.as_str())).findings;
    let server_dir = Path::new(server_path);
    let existing_server_pids = if server_dir.is_dir() {
        let executable = resolve_executable(server_dir, &config.server_executable);
        executable
            .is_file()
            .then(|| find_server_processes(server_dir, &executable))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    if !existing_server_pids.is_empty() {
        findings.push(finding(
            "duplicate-server",
            if existing_server_pids.len() > 1 {
                "Procesos Bedrock duplicados"
            } else {
                "Proceso Bedrock activo"
            },
            if existing_server_pids.len() > 1 {
                "warning"
            } else {
                "info"
            },
            format!(
                "Se detectaron {} proceso(s) en esta carpeta (PID {}). Confirma que no haya instancias duplicadas antes de iniciar otra.",
                existing_server_pids.len(),
                existing_server_pids
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            None,
        ));
    } else if server_dir.is_dir() {
        findings.push(finding(
            "duplicate-server",
            "Procesos duplicados",
            "success",
            "No se detectó otro proceso del servidor en esta carpeta.",
            None,
        ));
    }

    for port in BEDROCK_PORTS {
        match udp_port_available(port) {
            Some(true) => findings.push(finding(
                format!("udp-{port}"),
                format!("Puerto UDP {port}"),
                "success",
                "El puerto parece disponible para el servidor.",
                None,
            )),
            Some(false) if !existing_server_pids.is_empty() => findings.push(finding(
                format!("udp-{port}"),
                format!("Puerto UDP {port} en uso"),
                "success",
                "Hay un proceso Bedrock de esta carpeta activo; el puerto ocupado puede corresponder a esa instancia.",
                None,
            )),
            Some(false) => findings.push(finding(
                format!("udp-{port}"),
                format!("Puerto UDP {port} ocupado"),
                "error",
                "No se detectó un proceso Bedrock de esta carpeta que explique la ocupación. Revisa qué aplicación usa el puerto.",
                None,
            )),
            None => findings.push(finding(
                format!("udp-{port}"),
                format!("Puerto UDP {port}"),
                "warning",
                "Windows no permitió comprobar la disponibilidad local del puerto.",
                None,
            )),
        }
    }
    findings.extend(inspect_firewall());

    let playit_path = configured_playit_path(&app_handle, server_dir);
    match playit_path {
        Some(path) if path.is_file() => {
            let running = process_matches_executable(&path);
            findings.push(finding(
                "playit-executable",
                "Ejecutable de Playit",
                "success",
                format!("Encontrado: {}", path.display()),
                None,
            ));
            findings.push(finding(
                "playit-status",
                if running { "Playit está activo" } else { "Playit está detenido" },
                if running { "success" } else { "info" },
                if running {
                    "Se detectó el proceso localmente; no se inició ni se contactó la red."
                } else {
                    "El ejecutable existe, pero no se detectó un proceso activo. Inícialo manualmente si lo necesitas."
                },
                None,
            ));
        }
        _ => {
            findings.push(finding(
                "playit-executable",
                "Ejecutable de Playit no encontrado",
                "warning",
                "Configura o instala Playit si necesitas un túnel. La comprobación no descarga ni ejecuta nada.",
                None,
            ));
        }
    }

    if server_dir.is_dir() {
        findings.extend(scan_broken_addons(server_dir));
    } else {
        findings.push(finding(
            "addons",
            "Addons no comprobados",
            "info",
            "Configura una carpeta de servidor para revisar los addons instalados.",
            None,
        ));
    }

    Ok(DoctorReport {
        checked_at: chrono::Utc::now().to_rfc3339(),
        findings,
    })
}

fn validate_setup_path(path: &str, configured_executable: Option<&str>) -> SetupValidation {
    let mut findings = Vec::new();
    let trimmed_path = path.trim();
    if trimmed_path.is_empty() {
        findings.push(finding(
            "server-directory",
            "Carpeta del servidor sin configurar",
            "error",
            "Selecciona la carpeta de Bedrock Dedicated Server.",
            Some("configure-server"),
        ));
        return SetupValidation {
            valid: false,
            path: path.to_string(),
            executable_path: None,
            findings,
        };
    }

    let server_dir = PathBuf::from(trimmed_path);
    if !server_dir.is_dir() {
        findings.push(finding(
            "server-directory",
            "Carpeta del servidor no válida",
            "error",
            "La ruta no existe o no es una carpeta. Selecciona la carpeta correcta.",
            Some("configure-server"),
        ));
        return SetupValidation {
            valid: false,
            path: path.to_string(),
            executable_path: None,
            findings,
        };
    }
    findings.push(finding(
        "server-directory",
        "Carpeta del servidor",
        "success",
        "La carpeta seleccionada existe.",
        None,
    ));

    let executable = resolve_executable(
        &server_dir,
        configured_executable.unwrap_or("bedrock_server.exe"),
    );
    if executable.is_file() {
        findings.push(finding(
            "server-executable",
            "Ejecutable del servidor",
            "success",
            format!("Encontrado: {}", executable.display()),
            None,
        ));
    } else {
        findings.push(finding(
            "server-executable",
            "Falta el ejecutable del servidor",
            "error",
            format!(
                "No se encontró {}. Selecciona la carpeta que contiene el ejecutable Bedrock.",
                executable.display()
            ),
            Some("configure-server"),
        ));
    }

    let properties_path = server_dir.join("server.properties");
    match fs::read_to_string(&properties_path) {
        Ok(contents) => {
            let validation = validate_properties(&contents);
            findings.push(finding(
                "server-properties",
                "Archivo server.properties",
                if validation.issues.is_empty() { "success" } else { "error" },
                if validation.issues.is_empty() {
                    "El archivo se puede leer y contiene puertos UDP válidos."
                        .to_string()
                } else {
                    validation.issues.join(" ")
                },
                None,
            ));
            if let Some(version) = validation.version {
                findings.push(finding(
                    "server-version",
                    "Versión del servidor",
                    "success",
                    format!("Valor reportado en server.properties: {version}."),
                    None,
                ));
            } else {
                findings.push(finding(
                    "server-version",
                    "Versión no identificada",
                    "warning",
                    "server.properties no declara una versión. Comprueba la versión directamente en el paquete oficial del servidor.",
                    None,
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => findings.push(finding(
            "server-properties",
            "Falta server.properties",
            "error",
            "No se encontró el archivo de configuración. Completa la configuración inicial del servidor antes de usarlo.",
            None,
        )),
        Err(error) => findings.push(finding(
            "server-properties",
            "No se pudo leer server.properties",
            "error",
            format!("Revisa los permisos del archivo: {error}"),
            None,
        )),
    }

    match fs::read_to_string(server_dir.join("eula.txt")) {
        Ok(contents) => match validate_eula(&contents) {
            Some(true) => findings.push(finding(
                "eula",
                "EULA aceptada",
                "success",
                "eula.txt indica eula=true.",
                None,
            )),
            Some(false) => findings.push(finding(
                "eula",
                "EULA no aceptada",
                "error",
                "Revisa y acepta la EULA de Minecraft antes de iniciar el servidor.",
                None,
            )),
            None => findings.push(finding(
                "eula",
                "EULA sin respuesta válida",
                "warning",
                "No se encontró una línea eula=true o eula=false en eula.txt.",
                None,
            )),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => findings.push(finding(
            "eula",
            "Archivo EULA no presente",
            "warning",
            "No se encontró eula.txt. Bedrock no siempre distribuye este archivo; confirma que aceptaste la EULA oficial correspondiente a tu descarga.",
            None,
        )),
        Err(error) => findings.push(finding(
            "eula",
            "No se pudo leer la EULA",
            "warning",
            format!("Comprueba los permisos: {error}"),
            None,
        )),
    }

    let properties_path = server_dir.join("server.properties");
    let dir_readonly = fs::metadata(&server_dir)
        .map(|metadata| metadata.permissions().readonly())
        .unwrap_or(false);
    let properties_readonly = fs::metadata(&properties_path)
        .map(|metadata| metadata.permissions().readonly())
        .unwrap_or(false);
    let directory_access = write_access_without_writing(&server_dir, true);
    let properties_access = write_access_without_writing(&properties_path, false);
    if dir_readonly
        || properties_readonly
        || directory_access == Some(false)
        || properties_access == Some(false)
    {
        findings.push(finding(
            "permissions",
            "Permisos de escritura restringidos",
            "warning",
            "La carpeta o server.properties aparece como de solo lectura o Windows rechazó el acceso de escritura. Revisa sus permisos; Doctor nunca escribe un archivo de prueba.",
            None,
        ));
    } else if directory_access == Some(true) && properties_access == Some(true) {
        findings.push(finding(
            "permissions",
            "Permisos de escritura",
            "success",
            "Windows permitió abrir la carpeta y server.properties con acceso de escritura, sin modificar contenido.",
            None,
        ));
    } else {
        findings.push(finding(
            "permissions",
            "Permisos de escritura",
            "warning",
            "No se pudo confirmar el acceso ACL efectivo. Confirma que tu usuario puede modificar la carpeta; Doctor no escribe archivos de prueba.",
            None,
        ));
    }

    if let Some(available) = disk_free_bytes(&server_dir) {
        if available < REQUIRED_FREE_BYTES {
            findings.push(finding(
                "disk-space",
                "Poco espacio libre",
                "warning",
                format!(
                    "Quedan {} libres. Se recomiendan al menos 2 GiB para mundos, logs y actualizaciones.",
                    format_bytes(available)
                ),
                None,
            ));
        } else {
            findings.push(finding(
                "disk-space",
                "Espacio en disco",
                "success",
                format!(
                    "{} disponibles en el volumen del servidor.",
                    format_bytes(available)
                ),
                None,
            ));
        }
    } else {
        findings.push(finding(
            "disk-space",
            "Espacio en disco no disponible",
            "warning",
            "Windows no devolvió el espacio libre del volumen.",
            None,
        ));
    }

    let valid = findings.iter().all(|item| item.severity != "error");
    SetupValidation {
        valid,
        path: trimmed_path.to_string(),
        executable_path: Some(executable.to_string_lossy().to_string()),
        findings,
    }
}

fn validate_properties(contents: &str) -> PropertiesValidation {
    let values = parse_properties(contents);
    let mut issues = Vec::new();
    for key in ["server-port", "server-portv6"] {
        match values.get(key).and_then(|value| value.parse::<u16>().ok()) {
            Some(port) if port > 0 => {}
            Some(_) => issues.push(format!("{key} debe estar entre 1 y 65535.")),
            None => issues.push(format!("{key} falta o no es un puerto válido.")),
        }
    }
    PropertiesValidation {
        version: values
            .get("version")
            .or_else(|| values.get("server-version"))
            .filter(|value| !value.trim().is_empty())
            .cloned(),
        issues,
    }
}

struct PropertiesValidation {
    version: Option<String>,
    issues: Vec<String>,
}

fn parse_properties(contents: &str) -> HashMap<String, String> {
    contents
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            Some((key.trim().to_ascii_lowercase(), value.trim().to_string()))
        })
        .collect()
}

fn validate_eula(contents: &str) -> Option<bool> {
    contents.lines().find_map(|line| {
        let line = line.trim();
        if line.starts_with('#') {
            return None;
        }
        let (key, value) = line.split_once('=')?;
        if key.trim().eq_ignore_ascii_case("eula") {
            match value.trim().to_ascii_lowercase().as_str() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            }
        } else {
            None
        }
    })
}

fn resolve_executable(server_dir: &Path, configured: &str) -> PathBuf {
    let executable = PathBuf::from(configured.trim());
    if executable.is_absolute() {
        executable
    } else if executable.as_os_str().is_empty() {
        server_dir.join("bedrock_server.exe")
    } else {
        server_dir.join(executable)
    }
}

fn find_server_processes(server_dir: &Path, executable: &Path) -> Vec<u32> {
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    let target_dir = normalized_path(server_dir);
    let target_executable = normalized_path(executable);
    system
        .processes()
        .iter()
        .filter_map(|(pid, process)| {
            let process_executable = process.exe()?;
            let normalized = normalized_path(process_executable);
            let same_executable = normalized == target_executable;
            let same_named_executable = process_executable
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.eq_ignore_ascii_case("bedrock_server.exe"))
                .unwrap_or(false)
                && process_executable
                    .parent()
                    .map(normalized_path)
                    .map(|parent| parent == target_dir)
                    .unwrap_or(false);
            (same_executable || same_named_executable).then_some(pid.as_u32())
        })
        .collect()
}

fn process_matches_executable(executable: &Path) -> bool {
    let target = normalized_path(executable);
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    system
        .processes()
        .values()
        .filter_map(|process| process.exe())
        .any(|path| normalized_path(path) == target)
}

fn normalized_path(path: &Path) -> String {
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn udp_port_available(port: u16) -> Option<bool> {
    match std::net::UdpSocket::bind(("0.0.0.0", port)) {
        Ok(socket) => {
            drop(socket);
            match std::net::UdpSocket::bind(("::", port)) {
                Ok(socket) => {
                    drop(socket);
                    Some(true)
                }
                Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => Some(false),
                Err(_) => Some(true),
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => Some(false),
        Err(_) => None,
    }
}

fn configured_playit_path(app_handle: &AppHandle, server_dir: &Path) -> Option<PathBuf> {
    let playit_config = crate::database::get_playit_config(app_handle).ok();
    let configured = playit_config
        .map(|config| config.executable_path)
        .filter(|path| !path.trim().is_empty());
    let server_configured = crate::database::get_server_config(app_handle)
        .ok()
        .map(|config| config.playit_path)
        .filter(|path| !path.trim().is_empty());
    let configured_path = configured
        .into_iter()
        .chain(server_configured)
        .map(PathBuf::from)
        .find(|path| path.is_file());
    if configured_path.is_some() || !server_dir.is_dir() {
        return configured_path;
    }
    [
        server_dir.join("playit.exe"),
        server_dir.join("tools").join("playit").join("playit.exe"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn scan_broken_addons(server_dir: &Path) -> Vec<DiagnosticFinding> {
    let mut findings = Vec::new();
    let mut manifests = Vec::new();
    let mut seen_uuids = HashSet::new();
    for folder in ["behavior_packs", "resource_packs"] {
        let root = server_dir.join(folder);
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let folder_name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "addon".to_string());
            let manifest_path = path.join("manifest.json");
            let contents = match fs::read_to_string(&manifest_path) {
                Ok(contents) => contents,
                Err(_) => {
                    findings.push(finding(
                        format!("addon-{folder_name}"),
                        "Addon incompleto",
                        "warning",
                        format!("{folder_name} no tiene un manifest.json legible."),
                        None,
                    ));
                    continue;
                }
            };
            match validate_addon_manifest(&contents) {
                Ok((uuid, dependencies)) => {
                    if !seen_uuids.insert(uuid.clone()) {
                        findings.push(finding(
                            format!("addon-duplicate-{uuid}"),
                            "UUID de addon duplicado",
                            "warning",
                            format!("El UUID {uuid} aparece en más de un addon instalado."),
                            None,
                        ));
                    }
                    manifests.push((folder_name, uuid, dependencies));
                }
                Err(problem) => findings.push(finding(
                    format!("addon-{folder_name}"),
                    "Manifest de addon inválido",
                    "warning",
                    format!("{folder_name}: {problem}"),
                    None,
                )),
            }
        }
    }

    let installed: HashSet<String> = manifests.iter().map(|(_, uuid, _)| uuid.clone()).collect();
    for (name, _, dependencies) in &manifests {
        let missing: Vec<&String> = dependencies
            .iter()
            .filter(|dependency| !installed.contains(*dependency))
            .collect();
        if !missing.is_empty() {
            findings.push(finding(
                format!("addon-dependencies-{name}"),
                "Dependencias de addon ausentes",
                "warning",
                format!(
                    "{name} requiere UUID(s) no instalados: {}.",
                    missing
                        .iter()
                        .map(|value| value.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None,
            ));
        }
    }
    if findings.is_empty() {
        findings.push(finding(
            "addons",
            "Addons instalados",
            "success",
            "No se detectaron manifests rotos ni dependencias ausentes en las carpetas estándar.",
            None,
        ));
    }
    findings
}

fn validate_addon_manifest(contents: &str) -> Result<(String, Vec<String>), String> {
    let manifest: serde_json::Value =
        serde_json::from_str(contents).map_err(|error| format!("JSON inválido: {error}"))?;
    let header = manifest
        .get("header")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| "falta el objeto header".to_string())?;
    let uuid = header
        .get("uuid")
        .and_then(serde_json::Value::as_str)
        .filter(|uuid| !uuid.trim().is_empty())
        .ok_or_else(|| "falta header.uuid".to_string())?
        .to_string();
    if !header.get("version").map(is_version_value).unwrap_or(false) {
        return Err("falta una versión válida en header.version".to_string());
    }
    let modules = manifest
        .get("modules")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "falta el arreglo modules".to_string())?;
    if modules.is_empty() {
        return Err("modules está vacío".to_string());
    }
    let dependencies = manifest
        .get("dependencies")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|dependency| {
            dependency
                .get("uuid")
                .and_then(serde_json::Value::as_str)
                .filter(|uuid| !uuid.trim().is_empty())
                .map(str::to_string)
        })
        .collect();
    Ok((uuid, dependencies))
}

fn is_version_value(value: &serde_json::Value) -> bool {
    value
        .as_array()
        .map(|parts| parts.len() == 3 && parts.iter().all(serde_json::Value::is_u64))
        .unwrap_or(false)
}

fn inspect_firewall() -> Vec<DiagnosticFinding> {
    #[cfg(windows)]
    {
        return BEDROCK_PORTS
            .iter()
            .map(|port| match firewall_allows_udp(*port) {
                Some(true) => finding(
                    format!("firewall-{port}"),
                    format!("Firewall UDP {port}"),
                    "success",
                    "Se encontró una regla entrante UDP habilitada. La configuración del firewall se inspeccionó sin modificarla.",
                    None,
                ),
                Some(false) => finding(
                    format!("firewall-{port}"),
                    format!("Firewall UDP {port}"),
                    "warning",
                    format!("No se encontró una regla entrante UDP habilitada para el puerto {port}. No se cambió el firewall; solicita a un administrador que revise o cree la regla si el servidor debe aceptar conexiones entrantes."),
                    None,
                ),
                None => firewall_unavailable(*port),
            })
            .collect();
    }
    BEDROCK_PORTS
        .iter()
        .map(|port| firewall_unavailable(*port))
        .collect()
}

#[cfg(windows)]
fn firewall_allows_udp(port: u16) -> Option<bool> {
    use std::os::windows::ffi::OsStrExt;

    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    const KEY_READ: u32 = 0x20019;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_NO_MORE_ITEMS: i32 = 259;
    let subkey: Vec<u16> = std::ffi::OsStr::new(
        "SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy\\FirewallRules",
    )
    .encode_wide()
    .chain(Some(0))
    .collect();
    let mut key = 0isize;
    let opened =
        unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut key) };
    if opened != ERROR_SUCCESS {
        return None;
    }

    let mut count = 0u32;
    let mut max_name = 0u32;
    let mut max_data = 0u32;
    let queried = unsafe {
        RegQueryInfoKeyW(
            key,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut count,
            &mut max_name,
            &mut max_data,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if queried != ERROR_SUCCESS {
        unsafe {
            RegCloseKey(key);
        }
        return None;
    }

    let mut found = false;
    for index in 0..count {
        let mut name = vec![0u16; max_name as usize + 2];
        let mut data = vec![0u8; max_data as usize + 2];
        let mut name_len = name.len() as u32;
        let mut data_len = data.len() as u32;
        let mut value_type = 0u32;
        let result = unsafe {
            RegEnumValueW(
                key,
                index,
                name.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                &mut value_type,
                data.as_mut_ptr(),
                &mut data_len,
            )
        };
        if result == ERROR_NO_MORE_ITEMS {
            break;
        }
        if result != ERROR_SUCCESS || !matches!(value_type, REG_SZ | REG_EXPAND_SZ) {
            continue;
        }
        let wide: Vec<u16> = data[..data_len as usize]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect();
        let rule = String::from_utf16_lossy(&wide);
        if firewall_rule_matches(&rule, port) {
            found = true;
            break;
        }
    }
    unsafe {
        RegCloseKey(key);
    }
    Some(found)
}

fn firewall_rule_matches(rule: &str, port: u16) -> bool {
    let fields: HashMap<String, String> = rule
        .split('|')
        .filter_map(|field| {
            let (key, value) = field.split_once('=')?;
            Some((
                key.trim().to_ascii_lowercase(),
                value.trim().to_ascii_lowercase(),
            ))
        })
        .collect();
    if fields.get("action").map(String::as_str) != Some("allow")
        || fields.get("active").map(String::as_str) != Some("true")
        || fields.get("dir").map(String::as_str) != Some("in")
        || !matches!(
            fields.get("protocol").map(String::as_str),
            Some("17") | Some("udp")
        )
    {
        return false;
    }
    fields
        .get("lport")
        .map(|ports| {
            ports
                .split(',')
                .any(|entry| port_spec_contains(entry.trim(), port))
        })
        .unwrap_or(false)
}

fn port_spec_contains(spec: &str, port: u16) -> bool {
    if spec.eq_ignore_ascii_case("any") {
        return true;
    }
    if let Some((start, end)) = spec.split_once('-') {
        return match (start.trim().parse::<u16>(), end.trim().parse::<u16>()) {
            (Ok(start), Ok(end)) => (start..=end).contains(&port),
            _ => false,
        };
    }
    spec.parse::<u16>()
        .map(|value| value == port)
        .unwrap_or(false)
}

#[cfg(windows)]
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        key: isize,
        subkey: *const u16,
        options: u32,
        desired: u32,
        result: *mut isize,
    ) -> i32;
    fn RegQueryInfoKeyW(
        key: isize,
        class: *mut u16,
        class_len: *mut u32,
        reserved: *mut u32,
        subkeys: *mut u32,
        max_subkey_len: *mut u32,
        max_class_len: *mut u32,
        values: *mut u32,
        max_value_name_len: *mut u32,
        max_value_len: *mut u32,
        security_descriptor_len: *mut u32,
        last_write_time: *mut i64,
    ) -> i32;
    fn RegEnumValueW(
        key: isize,
        index: u32,
        value_name: *mut u16,
        value_name_len: *mut u32,
        reserved: *mut u32,
        value_type: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

fn firewall_unavailable(port: u16) -> DiagnosticFinding {
    finding(
        format!("firewall-{port}"),
        format!("Firewall UDP {port} sin comprobar"),
        "warning",
        "No se pudo leer la configuración del firewall. Doctor nunca cambia reglas; consulta a un administrador de Windows.",
        None,
    )
}

fn disk_free_bytes(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut available = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let success = unsafe {
            GetDiskFreeSpaceExW(path.as_ptr(), &mut available, &mut total, &mut total_free)
        };
        return (success != 0).then_some(available);
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDiskFreeSpaceExW(
        directory_name: *const u16,
        free_bytes_available: *mut u64,
        total_number_of_bytes: *mut u64,
        total_number_of_free_bytes: *mut u64,
    ) -> i32;
    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *mut std::ffi::c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: *mut std::ffi::c_void,
    ) -> isize;
    fn CloseHandle(handle: isize) -> i32;
}

fn format_bytes(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
}

fn write_access_without_writing(path: &Path, directory: bool) -> Option<bool> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        const FILE_ADD_FILE_OR_WRITE_DATA: u32 = 0x0002;
        const FILE_SHARE_ALL: u32 = 0x0000_0007;
        const OPEN_EXISTING: u32 = 3;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let wide_path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let flags = if directory {
            FILE_FLAG_BACKUP_SEMANTICS
        } else {
            0
        };
        let handle = unsafe {
            CreateFileW(
                wide_path.as_ptr(),
                FILE_ADD_FILE_OR_WRITE_DATA,
                FILE_SHARE_ALL,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                flags,
                std::ptr::null_mut(),
            )
        };
        if handle == -1 {
            return Some(false);
        }
        unsafe {
            CloseHandle(handle);
        }
        return Some(true);
    }
    #[cfg(not(windows))]
    {
        let _ = (path, directory);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        parse_properties, validate_addon_manifest, validate_eula, validate_properties,
        validate_setup_path,
    };

    #[test]
    fn setup_validator_reports_missing_directory_as_actionable_error() {
        let validation = validate_setup_path(" ", None);
        assert!(!validation.valid);
        assert_eq!(validation.findings[0].severity, "error");
        assert_eq!(
            validation.findings[0].safe_action.as_deref(),
            Some("configure-server")
        );
    }

    #[test]
    fn parses_properties_ignoring_comments_and_whitespace() {
        let parsed = parse_properties("# comment\n server-port = 19132 \nserver-portv6=19133\n");
        assert_eq!(parsed.get("server-port").map(String::as_str), Some("19132"));
        assert_eq!(
            parsed.get("server-portv6").map(String::as_str),
            Some("19133")
        );
    }

    #[test]
    fn rejects_missing_or_invalid_udp_ports() {
        let validation = validate_properties("server-port=0\nserver-portv6=invalid\n");
        assert_eq!(validation.issues.len(), 2);
    }

    #[test]
    fn reads_version_only_when_present() {
        assert_eq!(
            validate_properties("server-port=19132\nserver-portv6=19133\nversion=1.21.0")
                .version
                .as_deref(),
            Some("1.21.0")
        );
        assert_eq!(
            validate_properties("server-port=19132\nserver-portv6=19133")
                .version
                .as_deref(),
            None
        );
    }

    #[test]
    fn accepts_only_explicit_eula_boolean() {
        assert_eq!(validate_eula("# eula=false\neula=true"), Some(true));
        assert_eq!(validate_eula("eula=false"), Some(false));
        assert_eq!(validate_eula("eula=yes"), None);
    }

    #[test]
    fn validates_required_addon_manifest_fields_and_dependencies() {
        let valid = r#"{"header":{"uuid":"pack-id","version":[1,0,0]},"modules":[{"type":"data"}],"dependencies":[{"uuid":"dependency-id"}]}"#;
        let (uuid, dependencies) = validate_addon_manifest(valid).unwrap();
        assert_eq!(uuid, "pack-id");
        assert_eq!(dependencies, vec!["dependency-id"]);
        assert!(validate_addon_manifest(r#"{"header":{},"modules":[]}"#).is_err());
        assert!(validate_addon_manifest("{").is_err());
    }

    #[test]
    fn matches_only_enabled_inbound_udp_firewall_rules() {
        assert!(super::firewall_rule_matches(
            "v2|Action=Allow|Active=TRUE|Dir=In|Protocol=17|LPort=19130-19135",
            19132
        ));
        assert!(!super::firewall_rule_matches(
            "v2|Action=Block|Active=TRUE|Dir=In|Protocol=17|LPort=19132",
            19132
        ));
        assert!(!super::firewall_rule_matches(
            "v2|Action=Allow|Active=TRUE|Dir=Out|Protocol=17|LPort=19132",
            19132
        ));
    }
}
