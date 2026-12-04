use crate::models::{AddonInfo, AddonManifest, ImportResult, MigratedAddon};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;
use walkdir::WalkDir;
use zip::ZipArchive;

pub fn get_local_app_data() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()))
        .join("SERVER BEDROCK INTERFACE")
}

pub fn get_cache_dir() -> PathBuf {
    get_local_app_data().join("cache").join("downloads")
}

pub fn get_backups_dir() -> PathBuf {
    get_local_app_data().join("Backups")
}

pub fn ensure_dirs() -> Result<()> {
    fs::create_dir_all(get_cache_dir())?;
    fs::create_dir_all(get_backups_dir())?;
    Ok(())
}

pub fn sanitize_path(path: &Path, base: &Path) -> Result<PathBuf> {
    let canonical_base = fs::canonicalize(base)?;
    let canonical_path = fs::canonicalize(path)?;

    if !canonical_path.starts_with(&canonical_base) {
        anyhow::bail!("Path traversal attempt detected");
    }

    Ok(canonical_path)
}

pub fn extract_zip_safe(zip_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    let file = fs::File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut extracted_files = Vec::new();

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let outpath = dest_dir.join(file.name());

        // Security: prevent path traversal
        if let Ok(sanitized) = sanitize_path(&outpath, dest_dir) {
            if file.is_dir() {
                fs::create_dir_all(&sanitized)?;
            } else {
                if let Some(parent) = sanitized.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut outfile = fs::File::create(&sanitized)?;
                std::io::copy(&mut file, &mut outfile)?;
            }
            extracted_files.push(sanitized);
        } else {
            anyhow::bail!("Path traversal attempt in ZIP: {}", file.name());
        }
    }

    Ok(extracted_files)
}

pub fn find_manifest_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut manifests = Vec::new();

    for entry in WalkDir::new(dir).max_depth(3) {
        let entry = entry?;
        let path = entry.path();

        if path.file_name().and_then(|n| n.to_str()) == Some("manifest.json") {
            manifests.push(path.to_path_buf());
        }
    }

    Ok(manifests)
}

pub fn parse_manifest(manifest_path: &Path) -> Result<AddonManifest> {
    let content = fs::read_to_string(manifest_path)?;
    let manifest: AddonManifest = serde_json::from_str(&content)?;
    Ok(manifest)
}

pub fn get_addon_type_from_modules(modules: &[crate::models::ManifestModule]) -> String {
    let has_data = modules.iter().any(|m| m.r#type == "data");
    let has_resources = modules.iter().any(|m| m.r#type == "resources");

    match (has_data, has_resources) {
        (true, true) => "both".to_string(),
        (true, false) => "behavior_pack".to_string(),
        (false, true) => "resource_pack".to_string(),
        _ => "unknown".to_string(),
    }
}

pub fn version_vec_to_string(version: &[u32]) -> String {
    version
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

pub fn analyze_addon_directory(addon_dir: &Path) -> Result<Vec<AddonInfo>> {
    let mut addons = Vec::new();
    let manifests = find_manifest_files(addon_dir)?;

    for manifest_path in manifests {
        if let Ok(manifest) = parse_manifest(&manifest_path) {
            let addon_type = get_addon_type_from_modules(&manifest.modules);
            let version_str = version_vec_to_string(&manifest.header.version);
            let min_engine = manifest
                .header
                .min_engine_version
                .as_ref()
                .map(|v| version_vec_to_string(v));

            let dependencies: Vec<String> = manifest
                .dependencies
                .iter()
                .map(|d| d.uuid.clone())
                .collect();

            let addon = AddonInfo {
                id: Uuid::new_v4().to_string(),
                name: manifest.header.name.clone(),
                version: version_str,
                uuid: manifest.header.uuid.clone(),
                addon_type,
                file_path: manifest_path
                    .parent()
                    .unwrap_or(addon_dir)
                    .to_string_lossy()
                    .to_string(),
                original_path: None,
                is_active: false,
                dependencies,
                min_engine_version: min_engine,
                source: Some("migration".to_string()),
                manifest_json: serde_json::to_value(&manifest).unwrap_or_default(),
                created_at: chrono::Utc::now().to_rfc3339(),
                updated_at: chrono::Utc::now().to_rfc3339(),
            };

            addons.push(addon);
        }
    }

    Ok(addons)
}

pub fn import_addon_file(file_path: &Path, dest_dir: &Path) -> Result<ImportResult> {
    let extension = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let temp_dir = dest_dir.join(format!("temp_import_{}", Uuid::new_v4()));
    fs::create_dir_all(&temp_dir)?;

    let mut warnings = Vec::new();
    let mut addon_info = None;

    let result = match extension.as_str() {
        "mcaddon" | "mcpack" | "zip" => {
            let extracted = extract_zip_safe(file_path, &temp_dir)?;

            // Find manifests in extracted files
            let manifests = find_manifest_files(&temp_dir)?;

            if manifests.is_empty() {
                warnings.push("No manifest.json found in archive".to_string());
            }

            for manifest_path in manifests {
                if let Ok(manifest) = parse_manifest(&manifest_path) {
                    let addon_type = get_addon_type_from_modules(&manifest.modules);
                    let version_str = version_vec_to_string(&manifest.header.version);
                    let min_engine = manifest
                        .header
                        .min_engine_version
                        .as_ref()
                        .map(|v| version_vec_to_string(v));

                    let dependencies: Vec<String> = manifest
                        .dependencies
                        .iter()
                        .map(|d| d.uuid.clone())
                        .collect();

                    let final_dest = dest_dir.join(&manifest.header.uuid);
                    if final_dest.exists() {
                        warnings.push(format!(
                            "Addon with UUID {} already exists",
                            manifest.header.uuid
                        ));
                    }

                    addon_info = Some(AddonInfo {
                        id: Uuid::new_v4().to_string(),
                        name: manifest.header.name.clone(),
                        version: version_str,
                        uuid: manifest.header.uuid.clone(),
                        addon_type,
                        file_path: final_dest.to_string_lossy().to_string(),
                        original_path: Some(file_path.to_string_lossy().to_string()),
                        is_active: false,
                        dependencies,
                        min_engine_version: min_engine,
                        source: Some("manual".to_string()),
                        manifest_json: serde_json::to_value(&manifest).unwrap_or_default(),
                        created_at: chrono::Utc::now().to_rfc3339(),
                        updated_at: chrono::Utc::now().to_rfc3339(),
                    });

                    break; // Take first valid manifest
                }
            }

            if addon_info.is_none() {
                return Ok(ImportResult {
                    success: false,
                    addon: None,
                    error: Some("No valid manifest.json found in archive".to_string()),
                    warnings,
                });
            }

            // Move to final location
            if let Some(ref addon) = addon_info {
                let final_dest = Path::new(&addon.file_path);
                if final_dest.exists() {
                    fs::remove_dir_all(final_dest)?;
                }
                fs::rename(&temp_dir, final_dest)?;
            }

            Ok(ImportResult {
                success: true,
                addon: addon_info,
                error: None,
                warnings,
            })
        }
        _ => Ok(ImportResult {
            success: false,
            addon: None,
            error: Some(format!("Unsupported file type: {}", extension)),
            warnings,
        }),
    };

    // Cleanup temp dir if still exists
    if temp_dir.exists() {
        let _ = fs::remove_dir_all(&temp_dir);
    }

    result
}

pub fn migrate_addons_from_server(server_path: &Path) -> Result<Vec<MigratedAddon>> {
    let mut migrated = Vec::new();

    let behavior_packs_dir = server_path.join("behavior_packs");
    let resource_packs_dir = server_path.join("resource_packs");

    // Check behavior_packs
    if behavior_packs_dir.exists() {
        let addons = analyze_addon_directory(&behavior_packs_dir)?;
        for addon in addons {
            migrated.push(MigratedAddon {
                name: addon.name,
                addon_type: addon.addon_type,
                version: addon.version,
                uuid: addon.uuid,
                dependencies: addon.dependencies,
                original_path: addon.file_path,
                is_active: addon.is_active,
                source: addon.source,
            });
        }
    }

    // Check resource_packs
    if resource_packs_dir.exists() {
        let addons = analyze_addon_directory(&resource_packs_dir)?;
        for addon in addons {
            // Check if already added (same UUID)
            if !migrated.iter().any(|m| m.uuid == addon.uuid) {
                migrated.push(MigratedAddon {
                    name: addon.name,
                    addon_type: addon.addon_type,
                    version: addon.version,
                    uuid: addon.uuid,
                    dependencies: addon.dependencies,
                    original_path: addon.file_path,
                    is_active: addon.is_active,
                    source: addon.source,
                });
            }
        }
    }

    // Also check for _BP and _RP folders
    for entry in WalkDir::new(server_path).max_depth(2) {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with("_BP") || name.ends_with("_RP") {
                    let manifests = find_manifest_files(path)?;
                    for manifest_path in manifests {
                        if let Ok(manifest) = parse_manifest(&manifest_path) {
                            let addon_type = get_addon_type_from_modules(&manifest.modules);
                            let version_str = version_vec_to_string(&manifest.header.version);
                            let min_engine = manifest
                                .header
                                .min_engine_version
                                .as_ref()
                                .map(|v| version_vec_to_string(v));

                            let dependencies: Vec<String> = manifest
                                .dependencies
                                .iter()
                                .map(|d| d.uuid.clone())
                                .collect();

                            // Check if already added
                            if !migrated.iter().any(|m| m.uuid == manifest.header.uuid) {
                                migrated.push(MigratedAddon {
                                    name: manifest.header.name.clone(),
                                    addon_type,
                                    version: version_str,
                                    uuid: manifest.header.uuid.clone(),
                                    dependencies,
                                    original_path: path.to_string_lossy().to_string(),
                                    is_active: false,
                                    source: Some("migration_legacy".to_string()),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(migrated)
}

pub fn generate_migration_report(migrated: &[MigratedAddon], report_path: &Path) -> Result<()> {
    let mut content = String::new();
    content.push_str("SERVER BEDROCK INTERFACE ADDONS MIGRATION REPORT\n");
    content.push_str("==================================\n\n");
    content.push_str(&format!(
        "Generated: {}\n",
        chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
    ));
    content.push_str(&format!("Total addons found: {}\n\n", migrated.len()));

    for (i, addon) in migrated.iter().enumerate() {
        content.push_str(&format!("{}. {}\n", i + 1, addon.name));
        content.push_str(&format!("   Type: {}\n", addon.addon_type));
        content.push_str(&format!("   Version: {}\n", addon.version));
        content.push_str(&format!("   UUID: {}\n", addon.uuid));
        content.push_str(&format!("   Original Path: {}\n", addon.original_path));
        content.push_str(&format!(
            "   Active: {}\n",
            if addon.is_active { "Yes" } else { "No" }
        ));
        content.push_str(&format!(
            "   Source: {}\n",
            addon.source.as_deref().unwrap_or("Unknown")
        ));

        if !addon.dependencies.is_empty() {
            content.push_str("   Dependencies:\n");
            for dep in &addon.dependencies {
                content.push_str(&format!("     - {}\n", dep));
            }
        } else {
            content.push_str("   Dependencies: None\n");
        }
        content.push_str("\n");
    }

    fs::write(report_path, content)?;
    Ok(())
}

pub fn backup_addons(migrated: &[MigratedAddon], backup_dir: &Path) -> Result<PathBuf> {
    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let backup_path = backup_dir.join(format!("addons_backup_{}", timestamp));
    fs::create_dir_all(&backup_path)?;

    for addon in migrated {
        let src = Path::new(&addon.original_path);
        if src.exists() {
            let dest = backup_path.join(src.file_name().unwrap());
            copy_dir_all(src, &dest)?;
        }
    }

    Ok(backup_path)
}

pub(crate) fn copy_dir_all(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let dest_path = dest.join(entry.file_name());

        if path.is_dir() {
            copy_dir_all(&path, &dest_path)?;
        } else {
            fs::copy(&path, &dest_path)?;
        }
    }
    Ok(())
}

pub fn calculate_dir_size(path: &Path) -> Result<u64> {
    let mut size = 0u64;
    for entry in WalkDir::new(path) {
        let entry = entry?;
        if entry.file_type().is_file() {
            size += entry.metadata()?.len();
        }
    }
    Ok(size)
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;

    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }

    if unit_index == 0 {
        format!("{} {}", bytes, UNITS[unit_index])
    } else {
        format!("{:.2} {}", size, UNITS[unit_index])
    }
}
