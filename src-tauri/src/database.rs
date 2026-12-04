use crate::models::{AddonInfo, BackupInfo, ConsoleLog, PlayitConfig, ServerConfig, WorldInfo};
use rusqlite::{Connection, Result, params};
use std::path::PathBuf;
use tauri::Manager;

const DB_NAME: &str = "server_bedrock_interface.db";

fn get_db_path(app_handle: &tauri::AppHandle) -> PathBuf {
    let app_dir = app_handle
        .path()
        .app_data_dir()
        .expect("Failed to get app data directory");
    std::fs::create_dir_all(&app_dir).expect("Failed to create app data directory");
    app_dir.join(DB_NAME)
}

pub fn init_database(app_handle: &tauri::AppHandle) -> Result<()> {
    let db_path = get_db_path(app_handle);
    let conn = Connection::open(&db_path)?;

    // Create tables
    conn.execute(
        "CREATE TABLE IF NOT EXISTS server_config (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            server_path TEXT NOT NULL DEFAULT '',
            server_executable TEXT NOT NULL DEFAULT 'bedrock_server.exe',
            playit_path TEXT NOT NULL DEFAULT '',
            auto_start_playit BOOLEAN NOT NULL DEFAULT 1,
            auto_start_server BOOLEAN NOT NULL DEFAULT 0,
            readonly_mode BOOLEAN NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS addons (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            version TEXT NOT NULL,
            uuid TEXT NOT NULL,
            addon_type TEXT NOT NULL, -- 'behavior_pack', 'resource_pack', 'both'
            file_path TEXT NOT NULL,
            original_path TEXT,
            is_active BOOLEAN NOT NULL DEFAULT 0,
            dependencies TEXT NOT NULL DEFAULT '[]', -- JSON array of dependency UUIDs
            min_engine_version TEXT,
            source TEXT, -- 'manual', 'curseforge', 'migration', etc.
            manifest_json TEXT NOT NULL DEFAULT '{}',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS playit_config (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            executable_path TEXT NOT NULL DEFAULT '',
            is_authenticated BOOLEAN NOT NULL DEFAULT 0,
            tunnel_id TEXT,
            tunnel_port INTEGER,
            tunnel_protocol TEXT,
            last_known_status TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS worlds (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            path TEXT NOT NULL,
            is_active BOOLEAN NOT NULL DEFAULT 0,
            game_mode TEXT,
            difficulty TEXT,
            level_type TEXT,
            seed TEXT,
            version TEXT,
            size_bytes INTEGER DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS backups (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            backup_type TEXT NOT NULL, -- 'world', 'addons', 'full', 'config'
            source_path TEXT NOT NULL,
            backup_path TEXT NOT NULL,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'completed', -- 'completed', 'in_progress', 'failed', 'incomplete'
            metadata TEXT NOT NULL DEFAULT '{}', -- JSON for additional info
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS backup_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            destination TEXT NOT NULL DEFAULT '',
            retention_count INTEGER NOT NULL DEFAULT 20,
            max_total_bytes INTEGER NOT NULL DEFAULT 5368709120
        )",
        [],
    )?;
    conn.execute("INSERT OR IGNORE INTO backup_settings (id) VALUES (1)", [])?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS properties_history (
            id TEXT PRIMARY KEY,
            file_path TEXT NOT NULL,
            content TEXT NOT NULL,
            reason TEXT NOT NULL,
            backup_path TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS activity_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            actor TEXT NOT NULL,
            action TEXT NOT NULL,
            result TEXT NOT NULL,
            detail TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS server_sessions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            pid INTEGER NOT NULL,
            started_at TEXT NOT NULL DEFAULT (datetime('now')),
            ended_at TEXT,
            exit_code INTEGER
        );
        CREATE TABLE IF NOT EXISTS player_sessions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            xuid TEXT,
            started_at TEXT NOT NULL DEFAULT (datetime('now')),
            ended_at TEXT
        );
        CREATE TABLE IF NOT EXISTS server_statistics (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            peak_players INTEGER NOT NULL DEFAULT 0
        );
        INSERT OR IGNORE INTO server_statistics (id) VALUES (1);",
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS console_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp TEXT NOT NULL DEFAULT (datetime('now')),
            level TEXT NOT NULL, -- 'info', 'warn', 'error', 'debug', 'command', 'output'
            source TEXT NOT NULL, -- 'server', 'playit', 'system'
            message TEXT NOT NULL,
            raw_line TEXT
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_console_logs_timestamp ON console_logs(timestamp)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_console_logs_source ON console_logs(source)",
        [],
    )?;

    // Insert default config if not exists
    conn.execute("INSERT OR IGNORE INTO server_config (id) VALUES (1)", [])?;

    conn.execute("INSERT OR IGNORE INTO playit_config (id) VALUES (1)", [])?;

    Ok(())
}

pub fn get_db_connection(app_handle: &tauri::AppHandle) -> Result<Connection> {
    let db_path = get_db_path(app_handle);
    Connection::open(&db_path)
}

// Server Config
pub fn get_server_config(app_handle: &tauri::AppHandle) -> Result<ServerConfig> {
    let conn = get_db_connection(app_handle)?;
    let mut stmt = conn.prepare("SELECT * FROM server_config WHERE id = 1")?;
    let config = stmt.query_row([], |row| {
        Ok(ServerConfig {
            server_path: row.get(1)?,
            server_executable: row.get(2)?,
            playit_path: row.get(3)?,
            auto_start_playit: row.get(4)?,
            auto_start_server: row.get(5)?,
            readonly_mode: row.get(6)?,
        })
    })?;
    Ok(config)
}

pub fn update_server_config(app_handle: &tauri::AppHandle, config: &ServerConfig) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "UPDATE server_config SET 
            server_path = ?1,
            server_executable = ?2,
            playit_path = ?3,
            auto_start_playit = ?4,
            auto_start_server = ?5,
            readonly_mode = ?6,
            updated_at = datetime('now')
        WHERE id = 1",
        params![
            config.server_path,
            config.server_executable,
            config.playit_path,
            config.auto_start_playit,
            config.auto_start_server,
            config.readonly_mode,
        ],
    )?;
    Ok(())
}

// Addons
pub fn get_all_addons(app_handle: &tauri::AppHandle) -> Result<Vec<AddonInfo>> {
    let conn = get_db_connection(app_handle)?;
    let mut stmt = conn.prepare(
        "SELECT id, name, version, uuid, addon_type, file_path, original_path, is_active, dependencies, min_engine_version, source, manifest_json, created_at, updated_at FROM addons ORDER BY name"
    )?;
    let addons = stmt.query_map([], |row| {
        Ok(AddonInfo {
            id: row.get(0)?,
            name: row.get(1)?,
            version: row.get(2)?,
            uuid: row.get(3)?,
            addon_type: row.get(4)?,
            file_path: row.get(5)?,
            original_path: row.get(6)?,
            is_active: row.get(7)?,
            dependencies: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
            min_engine_version: row.get(9)?,
            source: row.get(10)?,
            manifest_json: serde_json::from_str(&row.get::<_, String>(11)?).unwrap_or_default(),
            created_at: row.get(12)?,
            updated_at: row.get(13)?,
        })
    })?;
    Ok(addons.filter_map(Result::ok).collect())
}

pub fn add_addon(app_handle: &tauri::AppHandle, addon: &AddonInfo) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "INSERT INTO addons (id, name, version, uuid, addon_type, file_path, original_path, is_active, dependencies, min_engine_version, source, manifest_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, datetime('now'), datetime('now'))",
        params![
            addon.id,
            addon.name,
            addon.version,
            addon.uuid,
            addon.addon_type,
            addon.file_path,
            addon.original_path,
            addon.is_active,
            serde_json::to_string(&addon.dependencies).unwrap_or_default(),
            addon.min_engine_version,
            addon.source,
            serde_json::to_string(&addon.manifest_json).unwrap_or_default(),
        ],
    )?;
    Ok(())
}

pub fn update_addon(app_handle: &tauri::AppHandle, addon: &AddonInfo) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "UPDATE addons SET 
            name = ?1,
            version = ?2,
            uuid = ?3,
            addon_type = ?4,
            file_path = ?5,
            original_path = ?6,
            is_active = ?7,
            dependencies = ?8,
            min_engine_version = ?9,
            source = ?10,
            manifest_json = ?11,
            updated_at = datetime('now')
        WHERE id = ?12",
        params![
            addon.name,
            addon.version,
            addon.uuid,
            addon.addon_type,
            addon.file_path,
            addon.original_path,
            addon.is_active,
            serde_json::to_string(&addon.dependencies).unwrap_or_default(),
            addon.min_engine_version,
            addon.source,
            serde_json::to_string(&addon.manifest_json).unwrap_or_default(),
            addon.id,
        ],
    )?;
    Ok(())
}

pub fn delete_addon(app_handle: &tauri::AppHandle, id: &str) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute("DELETE FROM addons WHERE id = ?1", params![id])?;
    Ok(())
}

// Playit Config
pub fn get_playit_config(app_handle: &tauri::AppHandle) -> Result<PlayitConfig> {
    let conn = get_db_connection(app_handle)?;
    let mut stmt = conn.prepare("SELECT * FROM playit_config WHERE id = 1")?;
    let config = stmt.query_row([], |row| {
        Ok(PlayitConfig {
            executable_path: row.get(1)?,
            is_authenticated: row.get(2)?,
            tunnel_id: row.get(3)?,
            tunnel_port: row.get(4)?,
            tunnel_protocol: row.get(5)?,
            last_known_status: row.get(6)?,
        })
    })?;
    Ok(config)
}

pub fn update_playit_config(app_handle: &tauri::AppHandle, config: &PlayitConfig) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "UPDATE playit_config SET 
            executable_path = ?1,
            is_authenticated = ?2,
            tunnel_id = ?3,
            tunnel_port = ?4,
            tunnel_protocol = ?5,
            last_known_status = ?6,
            updated_at = datetime('now')
        WHERE id = 1",
        params![
            config.executable_path,
            config.is_authenticated,
            config.tunnel_id,
            config.tunnel_port,
            config.tunnel_protocol,
            config.last_known_status,
        ],
    )?;
    Ok(())
}

// Worlds
pub fn get_all_worlds(app_handle: &tauri::AppHandle) -> Result<Vec<WorldInfo>> {
    let conn = get_db_connection(app_handle)?;
    let mut stmt = conn.prepare(
        "SELECT id, name, path, is_active, game_mode, difficulty, level_type, seed, version, size_bytes, created_at, updated_at FROM worlds ORDER BY name"
    )?;
    let worlds = stmt.query_map([], |row| {
        Ok(WorldInfo {
            id: row.get(0)?,
            name: row.get(1)?,
            path: row.get(2)?,
            is_active: row.get(3)?,
            game_mode: row.get(4)?,
            difficulty: row.get(5)?,
            level_type: row.get(6)?,
            seed: row.get(7)?,
            version: row.get(8)?,
            size_bytes: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    })?;
    Ok(worlds.filter_map(Result::ok).collect())
}

pub fn add_world(app_handle: &tauri::AppHandle, world: &WorldInfo) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "INSERT INTO worlds (id, name, path, is_active, game_mode, difficulty, level_type, seed, version, size_bytes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, datetime('now'), datetime('now'))",
        params![
            world.id,
            world.name,
            world.path,
            world.is_active,
            world.game_mode,
            world.difficulty,
            world.level_type,
            world.seed,
            world.version,
            world.size_bytes,
        ],
    )?;
    Ok(())
}

pub fn update_world(app_handle: &tauri::AppHandle, world: &WorldInfo) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "UPDATE worlds SET 
            name = ?1,
            path = ?2,
            is_active = ?3,
            game_mode = ?4,
            difficulty = ?5,
            level_type = ?6,
            seed = ?7,
            version = ?8,
            size_bytes = ?9,
            updated_at = datetime('now')
        WHERE id = ?10",
        params![
            world.name,
            world.path,
            world.is_active,
            world.game_mode,
            world.difficulty,
            world.level_type,
            world.seed,
            world.version,
            world.size_bytes,
            world.id,
        ],
    )?;
    Ok(())
}

pub fn delete_world(app_handle: &tauri::AppHandle, id: &str) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute("DELETE FROM worlds WHERE id = ?1", params![id])?;
    Ok(())
}

// Backups
pub fn get_all_backups(app_handle: &tauri::AppHandle) -> Result<Vec<BackupInfo>> {
    let conn = get_db_connection(app_handle)?;
    let mut stmt = conn.prepare(
        "SELECT id, name, backup_type, source_path, backup_path, size_bytes, status, metadata, created_at FROM backups ORDER BY created_at DESC"
    )?;
    let backups = stmt.query_map([], |row| {
        Ok(BackupInfo {
            id: row.get(0)?,
            name: row.get(1)?,
            backup_type: row.get(2)?,
            source_path: row.get(3)?,
            backup_path: row.get(4)?,
            size_bytes: row.get(5)?,
            status: row.get(6)?,
            metadata: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(),
            created_at: row.get(8)?,
        })
    })?;
    Ok(backups.filter_map(Result::ok).collect())
}

pub fn add_backup(app_handle: &tauri::AppHandle, backup: &BackupInfo) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "INSERT INTO backups (id, name, backup_type, source_path, backup_path, size_bytes, status, metadata, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, datetime('now'))",
        params![
            backup.id,
            backup.name,
            backup.backup_type,
            backup.source_path,
            backup.backup_path,
            backup.size_bytes,
            backup.status,
            serde_json::to_string(&backup.metadata).unwrap_or_default(),
        ],
    )?;
    Ok(())
}

pub fn update_backup_status(app_handle: &tauri::AppHandle, id: &str, status: &str) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "UPDATE backups SET status = ?1 WHERE id = ?2",
        params![status, id],
    )?;
    Ok(())
}

pub fn delete_backup(app_handle: &tauri::AppHandle, id: &str) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute("DELETE FROM backups WHERE id = ?1", params![id])?;
    Ok(())
}

// Console Logs
pub fn get_console_logs(
    app_handle: &tauri::AppHandle,
    limit: usize,
    offset: usize,
) -> Result<Vec<ConsoleLog>> {
    let conn = get_db_connection(app_handle)?;
    let mut stmt = conn.prepare(
        "SELECT id, timestamp, level, source, message, raw_line FROM console_logs ORDER BY timestamp DESC LIMIT ?1 OFFSET ?2"
    )?;
    let logs = stmt.query_map(params![limit as i64, offset as i64], |row| {
        Ok(ConsoleLog {
            id: row.get(0)?,
            timestamp: row.get(1)?,
            level: row.get(2)?,
            source: row.get(3)?,
            message: row.get(4)?,
            raw_line: row.get(5)?,
        })
    })?;
    Ok(logs.filter_map(Result::ok).collect())
}

pub fn add_console_log(app_handle: &tauri::AppHandle, log: &ConsoleLog) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute(
        "INSERT INTO console_logs (timestamp, level, source, message, raw_line) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![log.timestamp, log.level, log.source, log.message, log.raw_line],
    )?;
    Ok(())
}

pub fn clear_console_logs(app_handle: &tauri::AppHandle) -> Result<()> {
    let conn = get_db_connection(app_handle)?;
    conn.execute("DELETE FROM console_logs", [])?;
    Ok(())
}
