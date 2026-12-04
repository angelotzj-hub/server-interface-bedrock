use crate::database::{add_addon, delete_addon, get_all_addons, update_addon};
use crate::models::{
    ActivePacksInfo, AddonInfo, ImportResult, InstalledAddon, MigratedAddon, PackOrderResult,
    TrashEntry,
};
use crate::utils::{
    backup_addon_state, current_world_name, get_active_packs, install_addon_archive,
    list_addon_trash, move_active_pack, move_addon_to_trash, restore_addon_from_trash,
    scan_installed_addons, set_addon_classification_override, set_installed_addon_active,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

fn server_dir(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let config = crate::database::get_server_config(app_handle).map_err(|e| e.to_string())?;
    if config.server_path.trim().is_empty() {
        return Err("Configura la carpeta del servidor en Configuración".to_string());
    }
    let dir = PathBuf::from(&config.server_path);
    if !dir.exists() {
        return Err(format!(
            "La carpeta del servidor no existe: {}",
            dir.display()
        ));
    }
    Ok(dir)
}

fn world_names(server_dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(server_dir.join("worlds")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join("level.dat").exists() {
                names.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    names
}

fn sync_addon_record(app_handle: &AppHandle, addon: &AddonInfo) -> Result<AddonInfo, String> {
    let existing = get_all_addons(app_handle)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|a| a.uuid == addon.uuid);

    if let Some(mut current) = existing {
        current.name = addon.name.clone();
        current.version = addon.version.clone();
        current.addon_type = addon.addon_type.clone();
        current.file_path = addon.file_path.clone();
        current.original_path = addon.original_path.clone();
        current.is_active = addon.is_active;
        current.dependencies = addon.dependencies.clone();
        current.min_engine_version = addon.min_engine_version.clone();
        current.manifest_json = addon.manifest_json.clone();
        current.updated_at = chrono::Utc::now().to_rfc3339();
        update_addon(app_handle, &current).map_err(|e| e.to_string())?;
        Ok(current)
    } else {
        add_addon(app_handle, addon).map_err(|e| e.to_string())?;
        Ok(addon.clone())
    }
}

fn aggregate(results: Vec<ImportResult>) -> ImportResult {
    let mut warnings = Vec::new();
    let mut addon = None;
    let mut error = None;
    let mut any = false;

    for result in results {
        any |= result.success;
        warnings.extend(result.warnings);
        if addon.is_none() {
            addon = result.addon;
        }
        if !result.success && error.is_none() {
            error = result.error;
        }
    }

    ImportResult {
        success: any,
        addon,
        error: if any {
            None
        } else {
            error.or_else(|| Some("No se instaló ningún pack válido".to_string()))
        },
        warnings,
    }
}

fn installed_to_addon(item: &InstalledAddon) -> AddonInfo {
    AddonInfo {
        id: item.uuid.clone(),
        name: item.name.clone(),
        version: item.version.clone(),
        uuid: item.uuid.clone(),
        addon_type: item.addon_type.clone(),
        file_path: item.folder_path.clone(),
        original_path: None,
        is_active: item.active_in_current,
        dependencies: item.dependencies.clone(),
        min_engine_version: item.min_engine_version.clone(),
        source: Some("scan".to_string()),
        manifest_json: serde_json::json!({}),
        created_at: chrono::Utc::now().to_rfc3339(),
        updated_at: chrono::Utc::now().to_rfc3339(),
    }
}

#[tauri::command]
pub async fn list_addons(app_handle: AppHandle) -> Result<Vec<AddonInfo>, String> {
    crate::database::get_all_addons(&app_handle).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_addon(
    app_handle: AppHandle,
    file_path: String,
) -> Result<ImportResult, String> {
    let dir = server_dir(&app_handle)?;
    let results = install_addon_archive(Path::new(&file_path), &dir).map_err(|e| e.to_string())?;

    for result in &results {
        if let Some(addon) = &result.addon {
            let saved = sync_addon_record(&app_handle, addon)?;
            let _ = app_handle.emit("addon-installed", saved);
        }
    }

    let mut aggregated = aggregate(results);
    if let Some(saved) = aggregated.addon.as_ref().and_then(|a| {
        get_all_addons(&app_handle)
            .ok()?
            .into_iter()
            .find(|x| x.uuid == a.uuid)
    }) {
        aggregated.addon = Some(saved);
    }
    Ok(aggregated)
}

#[tauri::command]
pub async fn import_addon_files(
    app_handle: AppHandle,
    file_paths: Vec<String>,
) -> Result<Vec<ImportResult>, String> {
    let dir = server_dir(&app_handle)?;
    let mut results = Vec::new();

    for file_path in file_paths {
        match install_addon_archive(Path::new(&file_path), &dir) {
            Ok(file_results) => {
                for result in &file_results {
                    if let Some(addon) = &result.addon {
                        let saved = sync_addon_record(&app_handle, addon)?;
                        let _ = app_handle.emit("addon-installed", saved);
                    }
                }
                results.extend(file_results);
            }
            Err(e) => results.push(ImportResult {
                success: false,
                addon: None,
                error: Some(format!("{}: {}", file_path, e)),
                warnings: Vec::new(),
            }),
        }
    }

    Ok(results)
}

#[tauri::command]
pub async fn uninstall_addon(
    app_handle: AppHandle,
    addon_id: String,
    create_backup: bool,
) -> Result<bool, String> {
    let dir = server_dir(&app_handle)?;
    let db_addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;

    let db_match = db_addons
        .iter()
        .find(|a| a.id == addon_id || a.uuid == addon_id || a.file_path == addon_id)
        .cloned();

    let target_uuid = db_match
        .as_ref()
        .map(|a| a.uuid.clone())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| addon_id.clone());

    let installed = scan_installed_addons(&dir);
    let mut targets: Vec<InstalledAddon> = installed
        .iter()
        .filter(|a| {
            (!target_uuid.is_empty() && a.uuid == target_uuid)
                || a.folder_path == addon_id
                || a.uuid == addon_id
        })
        .cloned()
        .collect();

    if targets.is_empty() {
        if let Some(addon) = &db_match {
            targets.push(InstalledAddon {
                uuid: addon.uuid.clone(),
                name: addon.name.clone(),
                version: addon.version.clone(),
                addon_type: addon.addon_type.clone(),
                folder_path: addon.file_path.clone(),
                folder_name: String::new(),
                icon_path: None,
                active_worlds: Vec::new(),
                active_in_current: false,
                installed: Path::new(&addon.file_path).exists(),
                broken: false,
                problem: None,
                duplicate_uuid: false,
                dependencies: addon.dependencies.clone(),
                min_engine_version: addon.min_engine_version.clone(),
                has_scripts: false,
                warnings: Vec::new(),
                internal: false,
            });
        }
    }

    if targets.is_empty() {
        return Err("Addon no encontrado".to_string());
    }

    if create_backup {
        if let Some(world) = current_world_name(&dir) {
            if let Err(e) = backup_addon_state(&dir, &world) {
                log::warn!("No se pudo respaldar el mundo antes de desinstalar: {}", e);
            }
        }
    }

    // Remove it from every world, not just the current one.
    for world in world_names(&dir) {
        for target in &targets {
            let _ = set_installed_addon_active(
                &dir,
                &target.uuid,
                &target.addon_type,
                false,
                Some(&world),
            );
        }
    }

    let mut moved = 0;
    for target in &targets {
        if !target.folder_path.is_empty() && Path::new(&target.folder_path).exists() {
            move_addon_to_trash(Path::new(&target.folder_path), &target.uuid)
                .map_err(|e| e.to_string())?;
            moved += 1;
        }
    }

    for addon in db_addons
        .iter()
        .filter(|a| a.id == addon_id || (!target_uuid.is_empty() && a.uuid == target_uuid))
    {
        let _ = delete_addon(&app_handle, &addon.id);
    }

    let _ = app_handle.emit("addon-uninstalled", target_uuid.clone());
    Ok(moved > 0)
}

#[tauri::command]
pub async fn activate_addon(app_handle: AppHandle, addon_id: String) -> Result<AddonInfo, String> {
    set_addon_active_internal(&app_handle, &addon_id, true).await
}

#[tauri::command]
pub async fn deactivate_addon(
    app_handle: AppHandle,
    addon_id: String,
) -> Result<AddonInfo, String> {
    set_addon_active_internal(&app_handle, &addon_id, false).await
}

async fn set_addon_active_internal(
    app_handle: &AppHandle,
    addon_id: &str,
    active: bool,
) -> Result<AddonInfo, String> {
    let dir = server_dir(app_handle)?;
    let db_addons = get_all_addons(app_handle).map_err(|e| e.to_string())?;
    let db_match = db_addons
        .iter()
        .find(|a| a.id == addon_id || a.uuid == addon_id || a.file_path == addon_id)
        .cloned();

    let target = if let Some(addon) = &db_match {
        installed_to_addon(&InstalledAddon {
            uuid: addon.uuid.clone(),
            name: addon.name.clone(),
            version: addon.version.clone(),
            addon_type: addon.addon_type.clone(),
            folder_path: addon.file_path.clone(),
            folder_name: String::new(),
            icon_path: None,
            active_worlds: Vec::new(),
            active_in_current: active,
            installed: true,
            broken: false,
            problem: None,
            duplicate_uuid: false,
            dependencies: addon.dependencies.clone(),
            min_engine_version: addon.min_engine_version.clone(),
            has_scripts: false,
            warnings: Vec::new(),
            internal: false,
        })
    } else {
        scan_installed_addons(&dir)
            .into_iter()
            .find(|a| a.uuid == addon_id || a.folder_path == addon_id)
            .map(|i| installed_to_addon(&i))
            .ok_or_else(|| "Addon no encontrado".to_string())?
    };

    set_installed_addon_active(&dir, &target.uuid, &target.addon_type, active, None)
        .map_err(|e| e.to_string())?;

    let mut updated = target;
    updated.is_active = active;
    let saved = sync_addon_record(app_handle, &updated)?;

    let event = if active {
        "addon-activated"
    } else {
        "addon-deactivated"
    };
    let _ = app_handle.emit(event, saved.clone());

    Ok(saved)
}

#[tauri::command]
pub async fn list_installed_addons(app_handle: AppHandle) -> Result<Vec<InstalledAddon>, String> {
    let dir = server_dir(&app_handle)?;
    // Allow the webview to display pack_icon.png files from the server folder.
    let _ = app_handle
        .asset_protocol_scope()
        .allow_directory(&dir, true);
    Ok(scan_installed_addons(&dir))
}

#[tauri::command]
pub async fn set_addon_classification_cmd(
    _app_handle: AppHandle,
    uuid: String,
    folder_name: String,
    internal: bool,
) -> Result<bool, String> {
    set_addon_classification_override(&uuid, &folder_name, internal).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub async fn get_active_packs_cmd(app_handle: AppHandle) -> Result<ActivePacksInfo, String> {
    let dir = server_dir(&app_handle)?;
    get_active_packs(&dir, None).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn move_active_pack_cmd(
    app_handle: AppHandle,
    kind: String,
    uuid: String,
    delta: i32,
) -> Result<PackOrderResult, String> {
    let dir = server_dir(&app_handle)?;
    let result = move_active_pack(&dir, &kind, &uuid, delta).map_err(|e| e.to_string())?;
    let _ = app_handle.emit("pack-order-changed", result.world.clone());
    Ok(result)
}

#[tauri::command]
pub async fn set_addon_active_cmd(
    app_handle: AppHandle,
    uuid: String,
    addon_type: String,
    active: bool,
    world_name: Option<String>,
) -> Result<bool, String> {
    let dir = server_dir(&app_handle)?;
    set_installed_addon_active(&dir, &uuid, &addon_type, active, world_name.as_deref())
        .map_err(|e| e.to_string())?;
    let _ = app_handle.emit(
        if active {
            "addon-activated"
        } else {
            "addon-deactivated"
        },
        uuid,
    );
    Ok(true)
}

#[tauri::command]
pub async fn list_addon_trash_cmd(_app_handle: AppHandle) -> Result<Vec<TrashEntry>, String> {
    Ok(list_addon_trash())
}

#[tauri::command]
pub async fn restore_addon_trash_cmd(
    app_handle: AppHandle,
    trash_path: String,
) -> Result<bool, String> {
    restore_addon_from_trash(Path::new(&trash_path)).map_err(|e| e.to_string())?;
    let _ = app_handle.emit("addon-restored", trash_path);
    Ok(true)
}

#[tauri::command]
pub async fn analyze_addon(
    _app_handle: AppHandle,
    file_path: String,
) -> Result<ImportResult, String> {
    let temp_root = crate::utils::get_cache_dir().join(format!("analyze_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_root).map_err(|e| e.to_string())?;

    let outcome = (|| -> Result<ImportResult, String> {
        crate::utils::extract_zip_safe(Path::new(&file_path), &temp_root)
            .map_err(|e| e.to_string())?;
        let manifests = crate::utils::find_manifest_files(&temp_root).map_err(|e| e.to_string())?;
        if manifests.is_empty() {
            return Ok(ImportResult {
                success: false,
                addon: None,
                error: Some("No se encontró ningún manifest.json".to_string()),
                warnings: Vec::new(),
            });
        }
        for manifest_path in manifests {
            if let Ok(manifest) = crate::utils::parse_manifest(&manifest_path) {
                let addon_type = crate::utils::get_addon_type_from_modules(&manifest.modules);
                let addon = AddonInfo {
                    id: Uuid::new_v4().to_string(),
                    name: manifest.header.name.clone(),
                    version: crate::utils::version_vec_to_string(&manifest.header.version),
                    uuid: manifest.header.uuid.clone(),
                    addon_type,
                    file_path: String::new(),
                    original_path: Some(file_path.clone()),
                    is_active: false,
                    dependencies: manifest
                        .dependencies
                        .iter()
                        .filter(|d| !d.uuid.is_empty())
                        .map(|d| d.uuid.clone())
                        .collect(),
                    min_engine_version: manifest
                        .header
                        .min_engine_version
                        .as_ref()
                        .map(|v| crate::utils::version_vec_to_string(v)),
                    source: Some("analyze".to_string()),
                    manifest_json: serde_json::to_value(&manifest).unwrap_or_default(),
                    created_at: chrono::Utc::now().to_rfc3339(),
                    updated_at: chrono::Utc::now().to_rfc3339(),
                };
                return Ok(ImportResult {
                    success: true,
                    addon: Some(addon),
                    error: None,
                    warnings: Vec::new(),
                });
            }
        }
        Ok(ImportResult {
            success: false,
            addon: None,
            error: Some("manifest.json inválido".to_string()),
            warnings: Vec::new(),
        })
    })();

    let _ = std::fs::remove_dir_all(&temp_root);
    outcome
}

#[tauri::command]
pub async fn get_addon_details(
    app_handle: AppHandle,
    addon_id: String,
) -> Result<Option<AddonInfo>, String> {
    let addons = get_all_addons(&app_handle).map_err(|e| e.to_string())?;
    Ok(addons
        .into_iter()
        .find(|a| a.id == addon_id || a.uuid == addon_id))
}

#[tauri::command]
pub async fn check_dependencies(
    app_handle: AppHandle,
    addon_id: String,
) -> Result<DependencyCheckResult, String> {
    let dir = server_dir(&app_handle)?;
    let installed = scan_installed_addons(&dir);
    let target = installed
        .iter()
        .find(|a| a.uuid == addon_id || a.folder_path == addon_id);

    if let Some(target) = target {
        let mut missing = Vec::new();
        let mut conflicts = Vec::new();

        for dep_uuid in &target.dependencies {
            if !installed.iter().any(|a| a.uuid == *dep_uuid) {
                missing.push(dep_uuid.clone());
            }
        }
        if target.duplicate_uuid {
            for other in &installed {
                if other.folder_path != target.folder_path && other.uuid == target.uuid {
                    conflicts.push(other.folder_name.clone());
                }
            }
        }

        Ok(DependencyCheckResult {
            has_missing: !missing.is_empty(),
            missing_dependencies: missing,
            has_conflicts: !conflicts.is_empty(),
            conflicting_addons: conflicts,
        })
    } else {
        Err("Addon no encontrado".to_string())
    }
}

#[tauri::command]
pub async fn scan_addons_directory(app_handle: AppHandle) -> Result<Vec<AddonInfo>, String> {
    let dir = server_dir(&app_handle)?;
    let mut found: Vec<AddonInfo> = Vec::new();
    for item in scan_installed_addons(&dir) {
        if !item.uuid.is_empty() && !found.iter().any(|a| a.uuid == item.uuid) {
            found.push(installed_to_addon(&item));
        }
    }
    Ok(found)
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
