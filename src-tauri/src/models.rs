use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub server_path: String,
    pub server_executable: String,
    pub playit_path: String,
    pub auto_start_playit: bool,
    pub auto_start_server: bool,
    pub readonly_mode: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            server_path: String::new(),
            server_executable: "bedrock_server.exe".to_string(),
            playit_path: String::new(),
            auto_start_playit: true,
            auto_start_server: false,
            readonly_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddonInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub uuid: String,
    pub addon_type: String, // "behavior_pack", "resource_pack", "both"
    pub file_path: String,
    pub original_path: Option<String>,
    pub is_active: bool,
    pub dependencies: Vec<String>,
    pub min_engine_version: Option<String>,
    pub source: Option<String>,
    pub manifest_json: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddonManifest {
    pub header: ManifestHeader,
    #[serde(default)]
    pub modules: Vec<ManifestModule>,
    #[serde(default)]
    pub dependencies: Vec<ManifestDependency>,
    #[serde(default)]
    pub metadata: Option<ManifestMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ManifestMetadata {
    #[serde(default, deserialize_with = "deserialize_flexible_string_list")]
    pub authors: Vec<String>,
}

fn deserialize_flexible_string_list<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        Some(serde_json::Value::Array(items)) => Ok(items
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect()),
        Some(serde_json::Value::String(text)) => Ok(vec![text]),
        _ => Ok(Vec::new()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestHeader {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub uuid: String,
    #[serde(default, deserialize_with = "deserialize_flexible_version")]
    pub version: Vec<u32>,
    #[serde(default, deserialize_with = "deserialize_optional_flexible_version")]
    pub min_engine_version: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestModule {
    #[serde(rename = "type", default)]
    pub r#type: String, // "data", "resources", "script", "skin_pack", "persona"
    #[serde(default)]
    pub uuid: String,
    #[serde(default, deserialize_with = "deserialize_flexible_version")]
    pub version: Vec<u32>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestDependency {
    #[serde(default)]
    pub uuid: String,
    #[serde(default, deserialize_with = "deserialize_flexible_version")]
    pub version: Vec<u32>,
    #[serde(default, rename = "module_name")]
    pub module_name: Option<String>,
}

fn deserialize_flexible_version<'de, D>(deserializer: D) -> Result<Vec<u32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Array(items) => Ok(items
            .iter()
            .filter_map(|v| v.as_u64().map(|n| n as u32))
            .collect()),
        serde_json::Value::String(text) => Ok(text
            .split('.')
            .filter_map(|p| p.trim().parse::<u32>().ok())
            .collect()),
        _ => Ok(Vec::new()),
    }
}

fn deserialize_optional_flexible_version<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<u32>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Array(items)) => Ok(Some(
            items
                .iter()
                .filter_map(|v| v.as_u64().map(|n| n as u32))
                .collect(),
        )),
        Some(serde_json::Value::String(text)) => Ok(Some(
            text.split('.')
                .filter_map(|p| p.trim().parse::<u32>().ok())
                .collect(),
        )),
        Some(_) => Ok(None),
    }
}

/// A pack found on disk under behavior_packs / resource_packs / development_*.
/// This is what the "Instalados" tab shows, including packs the app did not install.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledAddon {
    pub uuid: String,
    pub name: String,
    pub version: String,
    pub addon_type: String,
    pub folder_path: String,
    pub folder_name: String,
    pub icon_path: Option<String>,
    pub active_worlds: Vec<String>,
    pub active_in_current: bool,
    pub installed: bool,
    pub broken: bool,
    pub problem: Option<String>,
    pub duplicate_uuid: bool,
    pub dependencies: Vec<String>,
    pub min_engine_version: Option<String>,
    pub has_scripts: bool,
    pub warnings: Vec<String>,
    /// Official/base pack or manually moved to the "Internos" tab.
    pub internal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashEntry {
    pub path: String,
    pub name: String,
    pub uuid: String,
    pub original_path: String,
    pub deleted_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayitConfig {
    pub executable_path: String,
    pub is_authenticated: bool,
    pub tunnel_id: Option<String>,
    pub tunnel_port: Option<u16>,
    pub tunnel_protocol: Option<String>,
    pub last_known_status: Option<String>,
}

impl Default for PlayitConfig {
    fn default() -> Self {
        Self {
            executable_path: String::new(),
            is_authenticated: false,
            tunnel_id: None,
            tunnel_port: None,
            tunnel_protocol: None,
            last_known_status: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_active: bool,
    pub game_mode: Option<String>,
    pub difficulty: Option<String>,
    pub level_type: Option<String>,
    pub seed: Option<String>,
    pub version: Option<String>,
    pub size_bytes: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub id: String,
    pub name: String,
    pub backup_type: String, // "world", "addons", "full", "config"
    pub source_path: String,
    pub backup_path: String,
    pub size_bytes: u64,
    pub status: String, // "completed", "in_progress", "failed", "incomplete"
    pub metadata: serde_json::Value,
    pub created_at: String,
}

/// Result of a world import / activation / restore.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldOperationResult {
    pub success: bool,
    pub world_name: String,
    pub world_path: String,
    pub replaced: bool,
    pub was_running: bool,
    pub backup_path: Option<String>,
    pub warnings: Vec<String>,
}

/// Read-only information about a `.mcworld` file before importing it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McworldInspection {
    pub valid: bool,
    pub suggested_name: String,
    pub exists: bool,
    pub level_dat: bool,
    pub file_count: usize,
    pub error: Option<String>,
}

/// One pack active in the current world, in world_*_packs.json order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivePack {
    pub uuid: String,
    pub name: String,
    pub version: serde_json::Value,
    pub folder_name: String,
    pub internal: bool,
    pub position: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivePacksInfo {
    pub world: String,
    pub behavior: Vec<ActivePack>,
    pub resource: Vec<ActivePack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackOrderResult {
    pub world: String,
    pub behavior: Vec<ActivePack>,
    pub resource: Vec<ActivePack>,
    pub backup_path: String,
    pub restart_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsoleLog {
    pub id: i64,
    pub timestamp: String,
    pub level: String,  // "info", "warn", "error", "debug", "command", "output"
    pub source: String, // "server", "playit", "system"
    pub message: String,
    pub raw_line: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    pub is_running: bool,
    pub pid: Option<u32>,
    pub uptime: Option<String>,
    pub memory_usage: Option<u64>,
    pub cpu_usage: Option<f32>,
    pub players_online: u32,
    pub max_players: u32,
    pub current_world: Option<String>,
    pub version: Option<String>,
    pub server_state: String,
    pub exit_code: Option<i32>,
    pub last_error: Option<String>,
    pub server_started: bool,
    pub process_alive: bool,
    pub port_responding: bool,
    pub port: Option<u16>,
    /// "raknet" or "nethernet". RakNet ping only applies to raknet.
    pub transport: Option<String>,
    /// Plain-language explanation when the server is down.
    pub error_hint: Option<String>,
    pub last_lines: Vec<String>,
}

impl Default for ServerStatus {
    fn default() -> Self {
        Self {
            is_running: false,
            pid: None,
            uptime: None,
            memory_usage: None,
            cpu_usage: None,
            players_online: 0,
            max_players: 0,
            current_world: None,
            version: None,
            server_state: "Detenido".to_string(),
            exit_code: None,
            last_error: None,
            server_started: false,
            process_alive: false,
            port_responding: false,
            port: None,
            transport: None,
            error_hint: None,
            last_lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayitStatus {
    pub is_running: bool,
    pub pid: Option<u32>,
    pub is_authenticated: bool,
    pub tunnel_info: Option<TunnelInfo>,
    pub uptime: Option<String>,
    pub tunnel_state: String,
    pub claim_link: Option<String>,
    pub last_lines: Vec<String>,
    /// 1) The configured executable exists.
    pub executable_detected: bool,
    /// 2) The process is alive.
    pub process_started: bool,
    /// 3) The agent reported connected / verified.
    pub agent_linked: bool,
    /// 4) At least one tunnel is reported as loaded/connected.
    pub tunnel_connected: bool,
    pub agent_id: Option<String>,
    pub tunnel_count: u32,
    /// Public address parsed from playit logs, when available.
    pub public_address: Option<String>,
}

impl Default for PlayitStatus {
    fn default() -> Self {
        Self {
            is_running: false,
            pid: None,
            is_authenticated: false,
            tunnel_info: None,
            uptime: None,
            tunnel_state: "No detectado".to_string(),
            claim_link: None,
            last_lines: Vec::new(),
            executable_detected: false,
            process_started: false,
            agent_linked: false,
            tunnel_connected: false,
            agent_id: None,
            tunnel_count: 0,
            public_address: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelInfo {
    pub tunnel_id: String,
    pub port: u16,
    pub protocol: String, // "tcp", "udp"
    pub address: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub name: String,
    pub uuid: Option<String>,
    pub xuid: Option<String>,
    pub platform: Option<String>,
    pub connected_at: String,
    pub ping: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub playit: PlayitConfig,
    pub theme: String,
    pub language: String,
    pub auto_refresh_interval: u32,
    pub show_demo_data: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            playit: PlayitConfig::default(),
            theme: "dark".to_string(),
            language: "es".to_string(),
            auto_refresh_interval: 5000,
            show_demo_data: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationResult {
    pub addons_found: Vec<MigratedAddon>,
    pub backup_path: String,
    pub report_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigratedAddon {
    pub name: String,
    pub addon_type: String,
    pub version: String,
    pub uuid: String,
    pub dependencies: Vec<String>,
    pub original_path: String,
    pub is_active: bool,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub success: bool,
    pub addon: Option<AddonInfo>,
    pub error: Option<String>,
    pub warnings: Vec<String>,
}
