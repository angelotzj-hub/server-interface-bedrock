use crate::database::{add_addon, delete_addon, get_all_addons, update_addon};
use crate::models::{AddonInfo, ImportResult, MigratedAddon};
use crate::utils::{analyze_addon_directory, get_cache_dir, import_addon_file};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

#[tauri::command]
pub async fn list_addons(app_handle: AppHandle) -> Result<Vec<AddonInfo>, String> {
    crate::database::get_all_addons(&app_handle).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_addon(
    app_handle: AppHandle,
    file_path: String,
) -> Result<ImportResult, String> {
    let path = PathBuf::from(&file_path);
    let addons_dir = get_addons_directory(&app_handle)?;

    let result = import_addon_file(&path, &addons_dir).map_err(|e| e.to_string())?;

    if result.success {
        if let Some(addon) = &result.addon {
            add_addon(&app_handle, addon).map_err(|e| e.to_string())?;

            let _ = app_handle.emit("addon-installed", addon.clone());
        }
    }

    Ok(result)
}

#[tauri::command]
pub async fn uninstall_addon(
    app_handle: AppHandle,
    addon_id: String,
    create_backup: bool,
) -> Result<bool, String> {
    let addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;
    let addon = addons.iter().find(|a| a.id == addon_id);

    if let Some(addon) = addon {
        if create_backup {
            // Create backup before deleting
            let backup_dir = crate::utils::get_backups_dir();
            let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
            let backup_path = backup_dir.join(format!("addon_{}_{}", addon.name, timestamp));

            if let Err(e) =
                crate::utils::copy_dir_all(&PathBuf::from(&addon.file_path), &backup_path)
            {
                log::warn!("Failed to create backup: {}", e);
            } else {
                let _ = crate::database::add_backup(&app_handle, &crate::models::BackupInfo {
                    id: Uuid::new_v4().to_string(),
                    name: format!("addon_{}_{}", addon.name, timestamp),
                    backup_type: "addons".to_string(),
                    source_path: addon.file_path.clone(),
                    backup_path: backup_path.to_string_lossy().to_string(),
                    size_bytes: crate::utils::calculate_dir_size(&PathBuf::from(&addon.file_path)).unwrap_or(0),
                    status: "completed".to_string(),
                    metadata: serde_json::json!({"addon_id": addon.id, "addon_name": addon.name}),
                    created_at: chrono::Utc::now().to_rfc3339(),
                }).map_err(|e| e.to_string());
            }
        }

        // Deactivate if active
        if addon.is_active {
            deactivate_addon_internal(&app_handle, &addon_id).await?;
        }

        // Delete files
        let addon_path = PathBuf::from(&addon.file_path);
        if addon_path.exists() {
            std::fs::remove_dir_all(&addon_path).map_err(|e| e.to_string())?;
        }

        // Remove from database
        delete_addon(&app_handle, &addon_id).map_err(|e| e.to_string())?;

        let _ = app_handle.emit("addon-uninstalled", addon_id.clone());

        Ok(true)
    } else {
        Err("Addon not found".to_string())
    }
}

#[tauri::command]
pub async fn activate_addon(app_handle: AppHandle, addon_id: String) -> Result<AddonInfo, String> {
    deactivate_addon_internal(&app_handle, &addon_id).await?;

    let mut addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;
    let addon = addons.iter_mut().find(|a| a.id == addon_id);

    if let Some(addon) = addon {
        addon.is_active = true;
        addon.updated_at = chrono::Utc::now().to_rfc3339();
        update_addon(&app_handle, addon).map_err(|e| e.to_string())?;

        // Update world packs JSON files
        update_world_packs(&app_handle, addon, true)
            .await
            .map_err(|e| e.to_string())?;

        let _ = app_handle.emit("addon-activated", addon.clone());

        Ok(addon.clone())
    } else {
        Err("Addon not found".to_string())
    }
}

#[tauri::command]
pub async fn deactivate_addon(
    app_handle: AppHandle,
    addon_id: String,
) -> Result<AddonInfo, String> {
    deactivate_addon_internal(&app_handle, &addon_id).await
}

async fn deactivate_addon_internal(
    app_handle: &AppHandle,
    addon_id: &str,
) -> Result<AddonInfo, String> {
    let mut addons = get_all_addons(app_handle).map_err(|e| e.to_string())?;
    let addon = addons.iter_mut().find(|a| a.id == addon_id);

    if let Some(addon) = addon {
        addon.is_active = false;
        addon.updated_at = chrono::Utc::now().to_rfc3339();
        update_addon(app_handle, addon).map_err(|e| e.to_string())?;

        // Update world packs JSON files
        update_world_packs(app_handle, addon, false)
            .await
            .map_err(|e| e.to_string())?;

        let _ = app_handle.emit("addon-deactivated", addon.clone());

        Ok(addon.clone())
    } else {
        Err("Addon not found".to_string())
    }
}

async fn update_world_packs(
    app_handle: &AppHandle,
    addon: &AddonInfo,
    activate: bool,
) -> Result<()> {
    let config = crate::database::get_server_config(app_handle)?;

    if config.server_path.is_empty() {
        return Ok(());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let worlds_dir = server_dir.join("worlds");

    if !worlds_dir.exists() {
        return Ok(());
    }

    // Get active world
    let worlds = crate::database::get_all_worlds(app_handle)?;
    let active_world = worlds.iter().find(|w| w.is_active);

    if let Some(world) = active_world {
        let world_dir = PathBuf::from(&world.path);

        // Update behavior packs
        if addon.addon_type == "behavior_pack" || addon.addon_type == "both" {
            update_pack_json(
                &world_dir.join("world_behavior_packs.json"),
                &addon.uuid,
                &addon.version,
                activate,
            )?;
        }

        // Update resource packs
        if addon.addon_type == "resource_pack" || addon.addon_type == "both" {
            update_pack_json(
                &world_dir.join("world_resource_packs.json"),
                &addon.uuid,
                &addon.version,
                activate,
            )?;
        }
    }

    Ok(())
}

fn update_pack_json(
    pack_json_path: &PathBuf,
    pack_uuid: &str,
    pack_version: &str,
    activate: bool,
) -> Result<()> {
    let mut packs: Vec<serde_json::Value> = if pack_json_path.exists() {
        let content = std::fs::read_to_string(pack_json_path)?;
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    };

    if activate {
        // Check if already exists
        if !packs.iter().any(|p| p["pack_id"] == pack_uuid) {
            packs.push(serde_json::json!({
                "pack_id": pack_uuid,
                "version": pack_version.split('.').map(|v| v.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>()
            }));
        }
    } else {
        // Remove the pack
        packs.retain(|p| p["pack_id"] != pack_uuid);
    }

    // Write atomically
    let temp_path = pack_json_path.with_extension("json.tmp");
    std::fs::write(&temp_path, serde_json::to_string_pretty(&packs)?)?;
    std::fs::rename(&temp_path, pack_json_path)?;

    Ok(())
}

#[tauri::command]
pub async fn analyze_addon(
    app_handle: AppHandle,
    file_path: String,
) -> Result<ImportResult, String> {
    let path = PathBuf::from(&file_path);
    let cache_dir = get_cache_dir();

    let result = import_addon_file(&path, &cache_dir).map_err(|e| e.to_string())?;

    Ok(result)
}

#[tauri::command]
pub async fn import_addon_files(
    app_handle: AppHandle,
    file_paths: Vec<String>,
) -> Result<Vec<ImportResult>, String> {
    let mut results = Vec::new();
    let addons_dir = get_addons_directory(&app_handle)?;

    for file_path in file_paths {
        let path = PathBuf::from(&file_path);
        let result = import_addon_file(&path, &addons_dir).map_err(|e| e.to_string())?;

        if result.success {
            if let Some(addon) = &result.addon {
                add_addon(&app_handle, addon).map_err(|e| e.to_string())?;
            }
        }

        results.push(result);
    }

    Ok(results)
}

#[tauri::command]
pub async fn get_addon_details(
    app_handle: AppHandle,
    addon_id: String,
) -> Result<Option<AddonInfo>, String> {
    let addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;
    Ok(addons.into_iter().find(|a| a.id == addon_id))
}

#[tauri::command]
pub async fn check_dependencies(
    app_handle: AppHandle,
    addon_id: String,
) -> Result<DependencyCheckResult, String> {
    let addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;
    let addon = addons.iter().find(|a| a.id == addon_id);

    if let Some(addon) = addon {
        let mut missing = Vec::new();
        let mut conflicts = Vec::new();

        for dep_uuid in &addon.dependencies {
            if !addons.iter().any(|a| a.uuid == *dep_uuid && a.is_active) {
                missing.push(dep_uuid.clone());
            }
        }

        // Check for UUID conflicts
        for other in &addons {
            if other.id != addon.id && other.uuid == addon.uuid && other.is_active {
                conflicts.push(other.name.clone());
            }
        }

        Ok(DependencyCheckResult {
            has_missing: !missing.is_empty(),
            missing_dependencies: missing,
            has_conflicts: !conflicts.is_empty(),
            conflicting_addons: conflicts,
        })
    } else {
        Err("Addon not found".to_string())
    }
}

#[tauri::command]
pub async fn scan_addons_directory(app_handle: AppHandle) -> Result<Vec<AddonInfo>, String> {
    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if config.server_path.is_empty() {
        return Ok(Vec::new());
    }

    let server_dir = PathBuf::from(&config.server_path);
    let mut found_addons = Vec::new();

    // Scan behavior_packs
    let bp_dir = server_dir.join("behavior_packs");
    if bp_dir.exists() {
        let addons = analyze_addon_directory(&bp_dir).map_err(|e| e.to_string())?;
        found_addons.extend(addons);
    }

    // Scan resource_packs
    let rp_dir = server_dir.join("resource_packs");
    if rp_dir.exists() {
        let addons = analyze_addon_directory(&rp_dir).map_err(|e| e.to_string())?;
        for addon in addons {
            if !found_addons.iter().any(|a| a.uuid == addon.uuid) {
                found_addons.push(addon);
            }
        }
    }

    Ok(found_addons)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackTestConfig {
    pub world_name: String,
    pub addon_ids: Vec<String>,
    pub game_mode: String,
    pub difficulty: String,
    pub max_players: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackTestResult {
    pub success: bool,
    pub test_dir: String,
    pub server_path: String,
    pub error: Option<String>,
    pub instructions: Vec<String>,
}

#[tauri::command]
pub async fn create_pack_test_environment(
    app_handle: AppHandle,
    config: PackTestConfig,
) -> Result<PackTestResult, String> {
    let server_config =
        crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if server_config.server_path.is_empty() {
        return Err("No server configured".to_string());
    }

    let server_dir = PathBuf::from(&server_config.server_path);
    let test_dir = server_dir.join("test_environment");

    // Create test environment directory
    std::fs::create_dir_all(&test_dir).map_err(|e| e.to_string())?;

    // Copy bedrock_server.exe to test environment
    let server_exe = server_dir.join(&server_config.server_executable);
    let test_exe = test_dir.join("bedrock_server.exe");
    if server_exe.exists() {
        std::fs::copy(&server_exe, &test_exe).map_err(|e| e.to_string())?;
    } else {
        return Err("Server executable not found".to_string());
    }

    // Copy server.properties and modify for test
    let server_props = server_dir.join("server.properties");
    let test_props = test_dir.join("server.properties");

    let mut props_content = if server_props.exists() {
        std::fs::read_to_string(&server_props).map_err(|e| e.to_string())?
    } else {
        String::new()
    };

    // Update properties for test environment
    props_content = props_content
        .lines()
        .map(|line| {
            if line.starts_with("level-name=") {
                format!("level-name={}", config.world_name)
            } else if line.starts_with("gamemode=") {
                format!("gamemode={}", config.game_mode)
            } else if line.starts_with("difficulty=") {
                format!("difficulty={}", config.difficulty)
            } else if line.starts_with("max-players=") {
                format!("max-players={}", config.max_players)
            } else if line.starts_with("server-port=") {
                "server-port=19133".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    // Add test-specific properties if not present
    if !props_content.contains("level-name=") {
        props_content.push_str(&format!("\nlevel-name={}", config.world_name));
    }
    if !props_content.contains("gamemode=") {
        props_content.push_str(&format!("\ngamemode={}", config.game_mode));
    }
    if !props_content.contains("difficulty=") {
        props_content.push_str(&format!("\ndifficulty={}", config.difficulty));
    }
    if !props_content.contains("max-players=") {
        props_content.push_str(&format!("\nmax-players={}", config.max_players));
    }
    if !props_content.contains("server-port=") {
        props_content.push_str("\nserver-port=19133");
    }
    if !props_content.contains("online-mode=") {
        props_content.push_str("\nonline-mode=false");
    }
    if !props_content.contains("allow-cheats=") {
        props_content.push_str("\nallow-cheats=true");
    }

    std::fs::write(&test_props, props_content).map_err(|e| e.to_string())?;

    // Get addons to test
    let addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;
    let selected_addons: Vec<&AddonInfo> = addons
        .iter()
        .filter(|a| config.addon_ids.contains(&a.id))
        .collect();

    // Create behavior_packs and resource_packs in test environment
    let test_bp_dir = test_dir.join("behavior_packs");
    let test_rp_dir = test_dir.join("resource_packs");
    std::fs::create_dir_all(&test_bp_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&test_rp_dir).map_err(|e| e.to_string())?;

    // Copy selected addons to test environment
    for addon in &selected_addons {
        let addon_path = PathBuf::from(&addon.file_path);
        let dest_dir = if addon.addon_type == "behavior_pack" {
            &test_bp_dir
        } else if addon.addon_type == "resource_pack" {
            &test_rp_dir
        } else {
            // For "both", copy to both
            let bp_dest = test_bp_dir.join(&addon.uuid);
            let rp_dest = test_rp_dir.join(&addon.uuid);
            if addon_path.exists() {
                crate::utils::copy_dir_all(&addon_path, &bp_dest).map_err(|e| e.to_string())?;
                crate::utils::copy_dir_all(&addon_path, &rp_dest).map_err(|e| e.to_string())?;
            }
            continue;
        };

        let dest = dest_dir.join(&addon.uuid);
        if addon_path.exists() {
            crate::utils::copy_dir_all(&addon_path, &dest).map_err(|e| e.to_string())?;
        }
    }

    // Generate world_behavior_packs.json and world_resource_packs.json
    let mut bp_packs = Vec::new();
    let mut rp_packs = Vec::new();

    for addon in &selected_addons {
        let version_parts: Vec<u32> = addon
            .version
            .split('.')
            .map(|v| v.parse().unwrap_or(0))
            .collect();

        let pack_entry = serde_json::json!({
            "pack_id": addon.uuid,
            "version": version_parts
        });

        if addon.addon_type == "behavior_pack" || addon.addon_type == "both" {
            bp_packs.push(pack_entry.clone());
        }
        if addon.addon_type == "resource_pack" || addon.addon_type == "both" {
            rp_packs.push(pack_entry);
        }
    }

    std::fs::write(
        test_dir.join("world_behavior_packs.json"),
        serde_json::to_string_pretty(&bp_packs).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    std::fs::write(
        test_dir.join("world_resource_packs.json"),
        serde_json::to_string_pretty(&rp_packs).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    // Create test instructions
    let instructions = vec![
        format!("Entorno de prueba creado en: {}", test_dir.display()),
        "Para iniciar el servidor de prueba:".to_string(),
        "1. Abre una terminal en la carpeta del entorno de prueba".to_string(),
        "2. Ejecuta: .\\bedrock_server.exe".to_string(),
        "3. Conéctate a localhost:19133 desde Minecraft Bedrock".to_string(),
        format!(
            "Addons incluidos: {}",
            selected_addons
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    ];

    Ok(PackTestResult {
        success: true,
        test_dir: test_dir.to_string_lossy().to_string(),
        server_path: test_exe.to_string_lossy().to_string(),
        error: None,
        instructions,
    })
}

#[tauri::command]
pub async fn cleanup_pack_test_environment(app_handle: AppHandle) -> Result<bool, String> {
    let server_config =
        crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if server_config.server_path.is_empty() {
        return Err("No server configured".to_string());
    }

    let server_dir = PathBuf::from(&server_config.server_path);
    let test_dir = server_dir.join("test_environment");

    if test_dir.exists() {
        std::fs::remove_dir_all(&test_dir).map_err(|e| e.to_string())?;
    }

    Ok(true)
}

#[tauri::command]
pub async fn get_pack_test_status(app_handle: AppHandle) -> Result<Option<PackTestResult>, String> {
    let server_config =
        crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if server_config.server_path.is_empty() {
        return Ok(None);
    }

    let server_dir = PathBuf::from(&server_config.server_path);
    let test_dir = server_dir.join("test_environment");

    if !test_dir.exists() {
        return Ok(None);
    }

    let test_exe = test_dir.join("bedrock_server.exe");

    Ok(Some(PackTestResult {
        success: true,
        test_dir: test_dir.to_string_lossy().to_string(),
        server_path: test_exe.to_string_lossy().to_string(),
        error: None,
        instructions: vec!["Entorno de prueba existente detectado".to_string()],
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationConfig {
    pub server_path: String,
    pub selected_addon_uuids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationResult {
    pub success: bool,
    pub addons_found: Vec<MigratedAddon>,
    pub backup_path: String,
    pub report_path: String,
    pub error: Option<String>,
    pub warnings: Vec<String>,
}

#[tauri::command]
pub async fn run_addon_migration(
    app_handle: AppHandle,
    config: MigrationConfig,
) -> Result<MigrationResult, String> {
    let server_path = PathBuf::from(&config.server_path);

    if !server_path.exists() {
        return Err("Server path does not exist".to_string());
    }

    // Migrate addons from server
    let mut all_migrated =
        crate::utils::migrate_addons_from_server(&server_path).map_err(|e| e.to_string())?;

    // Filter by selected UUIDs if provided
    if !config.selected_addon_uuids.is_empty() {
        all_migrated.retain(|a| config.selected_addon_uuids.contains(&a.uuid));
    }

    if all_migrated.is_empty() {
        return Ok(MigrationResult {
            success: true,
            addons_found: Vec::new(),
            backup_path: String::new(),
            report_path: String::new(),
            error: None,
            warnings: vec!["No addons found to migrate".to_string()],
        });
    }

    // Create backup directory
    let backup_dir = crate::utils::get_backups_dir();
    let backup_path =
        crate::utils::backup_addons(&all_migrated, &backup_dir).map_err(|e| e.to_string())?;

    // Generate report on desktop
    let desktop_path = dirs::desktop_dir()
        .unwrap_or_else(|| {
            std::env::var("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default()
        })
        .join("SERVER_BEDROCK_INTERFACE_ADDONS_ANTERIORES.txt");

    crate::utils::generate_migration_report(&all_migrated, &desktop_path)
        .map_err(|e| e.to_string())?;

    // Install selected addons to server addons directory
    let mut warnings = Vec::new();
    let addons_dir = get_addons_directory(&app_handle).map_err(|e| e.to_string())?;

    for migrated in &all_migrated {
        let src_path = PathBuf::from(&migrated.original_path);
        let dest_path = addons_dir.join(&migrated.uuid);

        if src_path.exists() {
            if dest_path.exists() {
                warnings.push(format!(
                    "Addon {} already exists in addons directory, skipping",
                    migrated.name
                ));
                continue;
            }

            crate::utils::copy_dir_all(&src_path, &dest_path).map_err(|e| e.to_string())?;

            // Add to database
            let addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;
            if !addons.iter().any(|a| a.uuid == migrated.uuid) {
                let addon_info = AddonInfo {
                    id: Uuid::new_v4().to_string(),
                    name: migrated.name.clone(),
                    version: migrated.version.clone(),
                    uuid: migrated.uuid.clone(),
                    addon_type: migrated.addon_type.clone(),
                    file_path: dest_path.to_string_lossy().to_string(),
                    original_path: Some(migrated.original_path.clone()),
                    is_active: false,
                    dependencies: migrated.dependencies.clone(),
                    min_engine_version: None,
                    source: Some("migration".to_string()),
                    manifest_json: serde_json::json!({}),
                    created_at: chrono::Utc::now().to_rfc3339(),
                    updated_at: chrono::Utc::now().to_rfc3339(),
                };
                add_addon(&app_handle, &addon_info).map_err(|e| e.to_string())?;
                let _ = app_handle.emit("addon-installed", addon_info.clone());
            }
        } else {
            warnings.push(format!(
                "Source path not found for {}: {}",
                migrated.name, migrated.original_path
            ));
        }
    }

    Ok(MigrationResult {
        success: true,
        addons_found: all_migrated,
        backup_path: backup_path.to_string_lossy().to_string(),
        report_path: desktop_path.to_string_lossy().to_string(),
        error: None,
        warnings,
    })
}

#[tauri::command]
pub async fn preview_addon_migration(
    app_handle: AppHandle,
    server_path: String,
) -> Result<Vec<MigratedAddon>, String> {
    let path = PathBuf::from(&server_path);

    if !path.exists() {
        return Err("Server path does not exist".to_string());
    }

    let migrated = crate::utils::migrate_addons_from_server(&path).map_err(|e| e.to_string())?;

    Ok(migrated)
}

pub(crate) fn get_addons_directory(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let config = crate::database::get_server_config(app_handle).map_err(|e| e.to_string())?;

    if config.server_path.is_empty() {
        // Use local app data as fallback
        let dir = crate::utils::get_local_app_data().join("addons");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    } else {
        let server_dir = PathBuf::from(&config.server_path);
        let addons_dir = server_dir.join("addons");
        std::fs::create_dir_all(&addons_dir).map_err(|e| e.to_string())?;
        Ok(addons_dir)
    }
}

#[derive(serde::Serialize)]
pub struct DependencyCheckResult {
    pub has_missing: bool,
    pub missing_dependencies: Vec<String>,
    pub has_conflicts: bool,
    pub conflicting_addons: Vec<String>,
}
