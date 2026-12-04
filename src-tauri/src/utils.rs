use crate::models::{
    ActivePack, ActivePacksInfo, AddonInfo, AddonManifest, ImportResult, InstalledAddon,
    MigratedAddon, PackOrderResult, TrashEntry,
};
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

/// Extract a ZIP safely: no absolute paths, no `..`, no symlinks, with size
/// and file-count limits. Also accepts backslash separators used by some zips.
pub fn extract_zip_safe(zip_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>> {
    const MAX_FILES: usize = 20_000;
    const MAX_TOTAL: u64 = 1024 * 1024 * 1024; // 1 GiB

    let file = fs::File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > MAX_FILES {
        anyhow::bail!(
            "El archivo contiene demasiados elementos ({} > {})",
            archive.len(),
            MAX_FILES
        );
    }

    fs::create_dir_all(dest_dir)?;
    let mut extracted_files = Vec::new();
    let mut total_size: u64 = 0;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let raw_name = entry.name().replace('\\', "/");

        if raw_name.starts_with('/') || raw_name.contains(':') {
            anyhow::bail!("Ruta absoluta no permitida en ZIP: {}", raw_name);
        }

        let parts: Vec<&str> = raw_name
            .split('/')
            .filter(|p| !p.is_empty() && *p != ".")
            .collect();

        if parts.iter().any(|p| *p == "..") {
            anyhow::bail!("Intento de salir de la carpeta en ZIP: {}", raw_name);
        }
        if parts.is_empty() {
            continue;
        }

        #[cfg(unix)]
        if entry
            .unix_mode()
            .map(|m| m & 0o170000 == 0o120000)
            .unwrap_or(false)
        {
            anyhow::bail!("Enlace simbólico no permitido en ZIP: {}", raw_name);
        }

        let mut outpath = dest_dir.to_path_buf();
        for part in &parts {
            outpath.push(part);
        }

        if entry.is_dir() {
            fs::create_dir_all(&outpath)?;
        } else {
            total_size = total_size.saturating_add(entry.size());
            if total_size > MAX_TOTAL {
                anyhow::bail!("El contenido descomprimido supera el límite de 1 GiB");
            }
            if let Some(parent) = outpath.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut outfile = fs::File::create(&outpath)?;
            std::io::copy(&mut entry, &mut outfile)?;
        }

        extracted_files.push(outpath);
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

/// Remove BOM, `//` / `/* */` comments and trailing commas so real-world
/// manifest.json files (which are not strict JSON) can still be read.
fn tolerant_json(input: &str) -> String {
    let input = input.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;

    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }

        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '/' => match chars.peek() {
                Some('/') => {
                    while let Some(&n) = chars.peek() {
                        if n == '\n' {
                            break;
                        }
                        chars.next();
                    }
                }
                Some('*') => {
                    chars.next();
                    let mut prev = '\0';
                    for n in chars.by_ref() {
                        if prev == '*' && n == '/' {
                            break;
                        }
                        prev = n;
                    }
                }
                _ => out.push(c),
            },
            _ => out.push(c),
        }
    }

    remove_trailing_commas(&out)
}

fn remove_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Find `pack.name=...` in texts/en_US.lang (or any en_* file). Falls back to
/// the pack folder name, never to the raw key.
fn resolve_pack_name(name: &str, dir: &Path) -> String {
    let looks_like_key = name.contains('.') && !name.contains(' ');
    if !looks_like_key {
        return name.to_string();
    }

    let texts = dir.join("texts");
    let mut candidates = vec![texts.join("en_US.lang"), texts.join("en_GB.lang")];
    if let Ok(entries) = fs::read_dir(&texts) {
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase();
            if fname.ends_with(".lang") && fname.starts_with("en") {
                candidates.push(path);
            }
        }
    }

    for lang in candidates {
        if let Ok(content) = fs::read_to_string(&lang) {
            for line in content.lines() {
                if let Some((key, value)) = line.split_once('=') {
                    if key.trim() == name {
                        let value = value.trim();
                        if !value.is_empty() {
                            return value.to_string();
                        }
                    }
                }
            }
        }
    }

    dir.file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(name)
        .to_string()
}

pub fn parse_manifest(manifest_path: &Path) -> Result<AddonManifest> {
    let content = fs::read_to_string(manifest_path)?;
    let cleaned = tolerant_json(&content);
    let mut manifest: AddonManifest = serde_json::from_str(&cleaned)?;
    let dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    manifest.header.name = resolve_pack_name(&manifest.header.name, dir);
    Ok(manifest)
}

/// Extract the first `x.y.z` version found in a string.
pub fn first_version(text: &str) -> Option<Vec<u32>> {
    let mut nums: Vec<u32> = Vec::new();
    let mut cur = String::new();

    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            cur.push(c);
        } else if c == '.' && !cur.is_empty() {
            nums.push(cur.parse().unwrap_or(0));
            cur.clear();
        } else {
            if !cur.is_empty() {
                nums.push(cur.parse().unwrap_or(0));
                cur.clear();
            }
            if nums.len() >= 3 {
                return Some(nums[..3].to_vec());
            }
            nums.clear();
        }
    }

    None
}

/// Best effort: server.properties `version=`, else the server folder name
/// (e.g. bedrock-server-1.26.66.11231), else release-notes.txt.
pub fn detect_server_version(server_dir: &Path) -> Option<Vec<u32>> {
    if let Ok(content) = fs::read_to_string(server_dir.join("server.properties")) {
        for line in content.lines() {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim().eq_ignore_ascii_case("version") {
                    if let Some(v) = first_version(value) {
                        return Some(v);
                    }
                }
            }
        }
    }

    if let Some(name) = server_dir.file_name().and_then(|n| n.to_str()) {
        if let Some(v) = first_version(name) {
            return Some(v);
        }
    }

    if let Ok(content) = fs::read_to_string(server_dir.join("release-notes.txt")) {
        if let Some(v) = first_version(&content) {
            return Some(v);
        }
    }

    None
}

pub fn current_world_name(server_dir: &Path) -> Option<String> {
    let content = fs::read_to_string(server_dir.join("server.properties")).ok()?;
    for line in content.lines() {
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("level-name") {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

pub fn sanitize_folder_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim().trim_matches('.').trim().to_string();
    if trimmed.is_empty() {
        "pack".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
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

pub fn version_array(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map(|v| v.trim().parse::<u32>().unwrap_or(0))
        .collect()
}

fn read_pack_ids(path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&content) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|v| {
            v.get("pack_id")
                .and_then(|x| x.as_str())
                .map(str::to_string)
        })
        .collect()
}

fn write_pack_json(
    pack_json_path: &Path,
    pack_uuid: &str,
    pack_version: &str,
    activate: bool,
) -> Result<()> {
    let mut packs: Vec<serde_json::Value> = if pack_json_path.exists() {
        let content = fs::read_to_string(pack_json_path)?;
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    };

    packs.retain(|p| p.get("pack_id").and_then(|v| v.as_str()) != Some(pack_uuid));
    if activate {
        packs.push(serde_json::json!({
            "pack_id": pack_uuid,
            "version": version_array(pack_version),
        }));
    }

    if let Some(parent) = pack_json_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp_path = pack_json_path.with_extension("json.tmp");
    fs::write(&temp_path, serde_json::to_string_pretty(&packs)?)?;
    fs::rename(&temp_path, pack_json_path)?;
    Ok(())
}

/// Find an existing pack folder with this UUID under a packs root.
pub fn find_folder_by_uuid(root: &Path, uuid: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Ok(manifests) = find_manifest_files(&path) {
            for manifest_path in manifests {
                if let Ok(manifest) = parse_manifest(&manifest_path) {
                    if manifest.header.uuid == uuid {
                        return Some(path);
                    }
                }
            }
        }
    }
    None
}

/// Back up the current world and its activation JSONs before changing addons.
pub fn backup_addon_state(server_dir: &Path, world_name: &str) -> Result<PathBuf> {
    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let backup_dir = get_backups_dir()
        .join("addons")
        .join(format!("addon_state_{}", timestamp));
    fs::create_dir_all(&backup_dir)?;

    let world_dir = server_dir.join("worlds").join(world_name);
    if world_dir.exists() {
        copy_dir_all(&world_dir, &backup_dir.join("world"))?;
        for file in ["world_behavior_packs.json", "world_resource_packs.json"] {
            let src = world_dir.join(file);
            if src.exists() {
                let _ = fs::copy(&src, backup_dir.join(file));
            }
        }
    }

    Ok(backup_dir)
}

fn known_uuids(server_dir: &Path) -> std::collections::HashSet<String> {
    scan_installed_addons(server_dir)
        .into_iter()
        .filter(|a| !a.uuid.is_empty())
        .map(|a| a.uuid)
        .collect()
}

fn manifest_has_scripts(manifest: &AddonManifest) -> bool {
    manifest
        .modules
        .iter()
        .any(|m| m.r#type == "script" || m.r#type == "javascript")
        || manifest
            .dependencies
            .iter()
            .any(|d| d.module_name.as_deref() == Some("@minecraft/server"))
}

/// Install every pack contained in a .mcaddon / .mcpack / .zip into the server.
/// Returns one result per pack (an .mcaddon can contain several).
pub fn install_addon_archive(file_path: &Path, server_dir: &Path) -> Result<Vec<ImportResult>> {
    let extension = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if !matches!(extension.as_str(), "mcaddon" | "mcpack" | "zip") {
        return Ok(vec![ImportResult {
            success: false,
            addon: None,
            error: Some(format!("Tipo de archivo no soportado: .{}", extension)),
            warnings: Vec::new(),
        }]);
    }

    let temp_dir = get_cache_dir().join(format!("import_{}", Uuid::new_v4()));
    fs::create_dir_all(&temp_dir)?;

    let outcome = (|| -> Result<Vec<ImportResult>> {
        extract_zip_safe(file_path, &temp_dir)?;

        let manifests = find_manifest_files(&temp_dir)?;
        if manifests.is_empty() {
            anyhow::bail!("No se encontró ningún manifest.json en el archivo");
        }

        let level_name = current_world_name(server_dir).unwrap_or_default();
        let world_dir = server_dir.join("worlds").join(&level_name);
        let world_exists = !level_name.is_empty() && world_dir.exists();

        if world_exists {
            if let Err(e) = backup_addon_state(server_dir, &level_name) {
                log::warn!("No se pudo respaldar el mundo antes de instalar: {}", e);
            }
        }

        let known = known_uuids(server_dir);
        let server_version = detect_server_version(server_dir);
        let mut results = Vec::new();
        let mut handled: std::collections::HashSet<String> = std::collections::HashSet::new();

        for manifest_path in manifests {
            let manifest = match parse_manifest(&manifest_path) {
                Ok(m) => m,
                Err(e) => {
                    results.push(ImportResult {
                        success: false,
                        addon: None,
                        error: Some(format!(
                            "manifest.json inválido en {}: {}",
                            manifest_path.display(),
                            e
                        )),
                        warnings: Vec::new(),
                    });
                    continue;
                }
            };

            if manifest.header.uuid.trim().is_empty() {
                results.push(ImportResult {
                    success: false,
                    addon: None,
                    error: Some("El manifest no tiene header.uuid".to_string()),
                    warnings: Vec::new(),
                });
                continue;
            }
            if !handled.insert(manifest.header.uuid.clone()) {
                continue;
            }

            let addon_type = get_addon_type_from_modules(&manifest.modules);
            if addon_type == "unknown" {
                results.push(ImportResult {
                    success: false,
                    addon: None,
                    error: Some(format!(
                        "'{}' no declara módulos data/resources",
                        manifest.header.name
                    )),
                    warnings: Vec::new(),
                });
                continue;
            }

            let version = version_vec_to_string(&manifest.header.version);
            let pack_dir = manifest_path.parent().unwrap_or(&temp_dir).to_path_buf();
            let fallback_name = pack_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("pack");
            let folder_base = sanitize_folder_name(if manifest.header.name.is_empty() {
                fallback_name
            } else {
                &manifest.header.name
            });

            let mut warnings = Vec::new();

            for dep in &manifest.dependencies {
                if !dep.uuid.is_empty() && !known.contains(&dep.uuid) {
                    warnings.push(format!(
                        "Dependencia no instalada: UUID {} (el addon podría no funcionar hasta instalarla)",
                        dep.uuid
                    ));
                }
            }
            if manifest_has_scripts(&manifest) {
                warnings.push(
                    "Usa scripts (@minecraft/server). El servidor debe permitir scripts/experimentos."
                        .to_string(),
                );
            }
            if let (Some(min), Some(server)) =
                (&manifest.header.min_engine_version, &server_version)
            {
                if version_vec_gt(min, server) {
                    warnings.push(format!(
                        "Requiere Minecraft {} o superior; el servidor parece ser {}.",
                        version_vec_to_string(min),
                        version_vec_to_string(server)
                    ));
                }
            }

            let has_data = addon_type == "behavior_pack" || addon_type == "both";
            let has_resources = addon_type == "resource_pack" || addon_type == "both";
            let mut roots: Vec<&str> = Vec::new();
            if has_data {
                roots.push("behavior_packs");
            }
            if has_resources {
                roots.push("resource_packs");
            }

            let mut final_folder = String::new();
            for root_name in roots {
                let root = server_dir.join(root_name);
                fs::create_dir_all(&root)?;

                let destination =
                    if let Some(existing) = find_folder_by_uuid(&root, &manifest.header.uuid) {
                        if let Some(old_manifest) = find_manifest_files(&existing)
                            .unwrap_or_default()
                            .iter()
                            .find_map(|m| parse_manifest(m).ok())
                        {
                            let old_version = version_vec_to_string(&old_manifest.header.version);
                            if !old_version.is_empty() && old_version != version {
                                warnings.push(format!(
                                    "Actualizado de la versión {} a {}",
                                    old_version, version
                                ));
                            }
                        }
                        if existing.exists() {
                            fs::remove_dir_all(&existing)?;
                        }
                        existing
                    } else {
                        let mut candidate = root.join(&folder_base);
                        let mut n = 2;
                        while candidate.exists() {
                            candidate = root.join(format!("{}_{}", folder_base, n));
                            n += 1;
                        }
                        candidate
                    };

                copy_dir_all(&pack_dir, &destination)?;
                final_folder = destination.to_string_lossy().to_string();

                if world_exists {
                    let json_name = if root_name == "behavior_packs" {
                        "world_behavior_packs.json"
                    } else {
                        "world_resource_packs.json"
                    };
                    if let Err(e) = write_pack_json(
                        &world_dir.join(json_name),
                        &manifest.header.uuid,
                        &version,
                        true,
                    ) {
                        warnings.push(format!("No se pudo activar en el mundo: {}", e));
                    }
                }
            }

            if !world_exists {
                warnings.push(format!(
                    "No se activó automáticamente: el mundo '{}' no existe.",
                    level_name
                ));
            }

            warnings.sort();
            warnings.dedup();

            if let Some(folder_name) = Path::new(&final_folder)
                .file_name()
                .and_then(|name| name.to_str())
            {
                record_app_installed_origin(&manifest.header.uuid, folder_name);
            }

            let addon = AddonInfo {
                id: Uuid::new_v4().to_string(),
                name: manifest.header.name.clone(),
                version: version.clone(),
                uuid: manifest.header.uuid.clone(),
                addon_type: addon_type.clone(),
                file_path: final_folder,
                original_path: Some(file_path.to_string_lossy().to_string()),
                is_active: world_exists,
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
                    .map(|v| version_vec_to_string(v)),
                source: Some("manual".to_string()),
                manifest_json: serde_json::to_value(&manifest).unwrap_or_default(),
                created_at: chrono::Utc::now().to_rfc3339(),
                updated_at: chrono::Utc::now().to_rfc3339(),
            };

            results.push(ImportResult {
                success: true,
                addon: Some(addon),
                error: None,
                warnings,
            });
        }

        if results.is_empty() {
            anyhow::bail!("No se pudo instalar ningún pack válido del archivo");
        }

        Ok(results)
    })();

    let _ = fs::remove_dir_all(&temp_dir);
    outcome
}

fn version_vec_gt(a: &[u32], b: &[u32]) -> bool {
    for i in 0..3 {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

// ---------------------------------------------------- pack classification

const INTERNAL_FOLDER_PREFIXES: [&str; 7] = [
    "vanilla",
    "chemistry",
    "experimental",
    "editor",
    "education",
    "debug",
    "server_",
];

fn classification_store_path() -> PathBuf {
    get_local_app_data().join("addon_classification.json")
}

fn origin_store_path() -> PathBuf {
    get_local_app_data().join("addon_origins.json")
}

fn read_flat_store(path: &Path) -> std::collections::HashMap<String, String> {
    fs::read_to_string(path)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

fn write_flat_store(
    path: &Path,
    map: &std::collections::HashMap<String, String>,
) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_string_pretty(map)?)?;
    fs::rename(&temp, path)?;
    Ok(())
}

pub(crate) fn addon_keys(uuid: &str, folder_name: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let uuid = uuid.trim().to_lowercase();
    if !uuid.is_empty() {
        keys.push(format!("uuid:{}", uuid));
    }
    let folder = folder_name.trim().to_lowercase();
    if !folder.is_empty() {
        keys.push(format!("folder:{}", folder));
    }
    keys
}

/// Saved manual moves: `"internal"` / `"external"` per UUID or folder name.
pub(crate) fn load_classification_overrides() -> std::collections::HashMap<String, String> {
    read_flat_store(&classification_store_path())
}

pub fn set_addon_classification_override(
    uuid: &str,
    folder_name: &str,
    internal: bool,
) -> Result<()> {
    let mut store = load_classification_overrides();
    let value = if internal { "internal" } else { "external" };
    for key in addon_keys(uuid, folder_name) {
        store.insert(key, value.to_string());
    }
    write_flat_store(&classification_store_path(), &store)
}

fn load_app_installed_origins() -> std::collections::HashSet<String> {
    read_flat_store(&origin_store_path()).into_keys().collect()
}

/// Remember that a pack was installed from this app, so it stays in "Externos".
pub(crate) fn record_app_installed_origin(uuid: &str, folder_name: &str) {
    let mut store = read_flat_store(&origin_store_path());
    for key in addon_keys(uuid, folder_name) {
        store.insert(key, "app".to_string());
    }
    let _ = write_flat_store(&origin_store_path(), &store);
}

pub(crate) fn folder_looks_official(folder_name: &str) -> bool {
    let lower = folder_name.trim().to_lowercase();
    INTERNAL_FOLDER_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

pub(crate) fn authors_include_mojang(manifest: &AddonManifest) -> bool {
    manifest
        .metadata
        .as_ref()
        .map(|metadata| {
            metadata
                .authors
                .iter()
                .any(|author| author.to_lowercase().contains("mojang"))
        })
        .unwrap_or(false)
}

fn classification_is_internal(
    uuid: &str,
    folder_name: &str,
    manifest: Option<&AddonManifest>,
    official_uuids: &std::collections::HashSet<String>,
    overrides: &std::collections::HashMap<String, String>,
    app_origins: &std::collections::HashSet<String>,
) -> bool {
    let keys = addon_keys(uuid, folder_name);
    for key in &keys {
        if let Some(value) = overrides.get(key) {
            return value == "internal";
        }
    }
    // Anything installed from the app is external unless manually moved.
    if keys.iter().any(|key| app_origins.contains(key)) {
        return false;
    }
    if folder_looks_official(folder_name) {
        return true;
    }
    if manifest.map(authors_include_mojang).unwrap_or(false) {
        return true;
    }
    !uuid.is_empty() && official_uuids.contains(&uuid.trim().to_lowercase())
}

/// UUIDs shipped with a clean Bedrock Dedicated Server. Kept as a fallback for
/// servers that rename the official folders but still keep the same packs.
const KNOWN_OFFICIAL_UUIDS: [&str; 22] = [
    "fe9f8597-5454-481a-8730-8d070a8e2e58", // vanilla behavior
    "0575c61f-a5da-4b7f-9961-ffda2908861e", // vanilla resource
    "9ae3d2cc-7811-404c-b578-cb27689c8ac5", // vanilla_base resource
    "6baf8b62-8948-4c99-bb1e-a0cb35dc4579", // chemistry behavior
    "0fba4063-dba1-4281-9b89-ff9390653530", // chemistry resource
    "3222066e-79d0-4573-9e15-93472d32cbd5", // editor behavior
    "c49eddae-4897-45f4-a08c-e5e859740624", // editor resource
    "37ca4282-69e9-4402-b40b-0b07de579f02", // server_library
    "f53f490f-9d47-45ca-86de-0946b6d1c366", // server_ui_library
    "bd153b33-db00-4da4-8a6f-293371711e97", // server_editor_library
    "05112080-727b-4ed4-98d4-b099fc75f2be", // experimental_creator_cameras
    "32dd7cc5-e6fb-46f3-ace9-15aa250989a6", // experimental_poi
    "0ffb286d-6ee3-4243-a640-b46898344a8e", // experimental_vanilla_shapes
    "0127bd67-dc5b-45c2-8d5b-1d65876d5679", // experimental_villager_trade
    "463a758b-b207-41d2-88ed-50b4bc034e03", // experimental_y_2026_drop_4
    "91b9e624-dda6-43f3-a567-8025c53860b5", // chemistry_1.20.50 behavior
    "5017d347-e962-47c0-9ace-d377321afd23", // chemistry_1.20.60 behavior
    "86b72e11-be78-4802-95cf-1dd70a46ee1f", // chemistry_1.21.0 behavior
    "34a4d6dd-3b78-48c8-88cd-ff6dfe36458c", // chemistry_1.21.10/20 behavior
    "006c322a-5634-4591-8803-ef704ee5593a", // chemistry_1.21.30 behavior
    "86b1dfd4-049f-465a-a62a-6bc196550499", // chemistry_1.26.40 behavior
    "d34cfa4b-2ad1-453d-a0db-668b429a3ea0", // chemistry_1.26.40 resource
];

/// Build the official base-server UUID list from real server files instead of
/// hardcoding a single server version.
pub(crate) fn official_pack_uuids(server_dir: &Path) -> std::collections::HashSet<String> {
    use std::collections::HashSet;

    let mut uuids: HashSet<String> = KNOWN_OFFICIAL_UUIDS
        .iter()
        .map(|uuid| uuid.to_string())
        .collect();

    // Newer servers ship this manifest list. Use it when present.
    if let Ok(content) = fs::read_to_string(server_dir.join("valid_known_packs.json")) {
        if let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(&content) {
            for value in values {
                if let Some(uuid) = value.get("uuid").and_then(|v| v.as_str()) {
                    if !uuid.trim().is_empty() {
                        uuids.insert(uuid.trim().to_lowercase());
                    }
                }
            }
        }
    }

    // Also learn the UUIDs of the official packs that are actually on disk.
    for root_name in ["behavior_packs", "resource_packs"] {
        let root = server_dir.join(root_name);
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let folder_name = entry.file_name().to_string_lossy().to_string();
            if !folder_looks_official(&folder_name) || !entry.path().is_dir() {
                continue;
            }
            for manifest_path in find_manifest_files(&entry.path()).unwrap_or_default() {
                if let Ok(manifest) = parse_manifest(&manifest_path) {
                    if !manifest.header.uuid.trim().is_empty() {
                        uuids.insert(manifest.header.uuid.trim().to_lowercase());
                    }
                }
            }
        }
    }

    uuids
}

/// Scan all pack folders (including development_*) and cross-check with the
/// activation JSONs of every world.
pub fn scan_installed_addons(server_dir: &Path) -> Vec<InstalledAddon> {
    use std::collections::{HashMap, HashSet};

    let current_world = current_world_name(server_dir).unwrap_or_default();
    let worlds_dir = server_dir.join("worlds");

    // uuid -> worlds where it appears as active
    let mut active_worlds: HashMap<String, Vec<String>> = HashMap::new();
    let mut world_json: HashMap<String, (HashSet<String>, HashSet<String>)> = HashMap::new();

    if let Ok(entries) = fs::read_dir(&worlds_dir) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let world_name = entry.file_name().to_string_lossy().to_string();
            let bp = read_pack_ids(&dir.join("world_behavior_packs.json"));
            let rp = read_pack_ids(&dir.join("world_resource_packs.json"));
            for id in bp.iter().chain(rp.iter()) {
                active_worlds
                    .entry(id.clone())
                    .or_default()
                    .push(world_name.clone());
            }
            world_json.insert(
                world_name,
                (bp.into_iter().collect(), rp.into_iter().collect()),
            );
        }
    }

    let (cur_bp, cur_rp) = world_json.get(&current_world).cloned().unwrap_or_default();

    let scans = [
        ("behavior_packs", "behavior_pack"),
        ("development_behavior_packs", "behavior_pack"),
        ("resource_packs", "resource_pack"),
        ("development_resource_packs", "resource_pack"),
    ];

    let mut addons: Vec<InstalledAddon> = Vec::new();
    let mut uuid_count: HashMap<String, usize> = HashMap::new();
    let server_version = detect_server_version(server_dir);
    let overrides = load_classification_overrides();
    let app_origins = load_app_installed_origins();
    let official_uuids = official_pack_uuids(server_dir);

    for (folder, expected_type) in scans {
        let root = server_dir.join(folder);
        if !root.exists() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().to_string();
            let manifests = find_manifest_files(&dir).unwrap_or_default();
            let manifest = manifests.iter().find_map(|m| parse_manifest(m).ok());

            match manifest {
                Some(manifest) => {
                    let addon_type = get_addon_type_from_modules(&manifest.modules);
                    let version = version_vec_to_string(&manifest.header.version);
                    let uuid = manifest.header.uuid.clone();
                    let internal = classification_is_internal(
                        &uuid,
                        &folder_name,
                        Some(&manifest),
                        &official_uuids,
                        &overrides,
                        &app_origins,
                    );
                    let mut warnings = Vec::new();

                    *uuid_count.entry(uuid.clone()).or_insert(0) += 1;

                    if manifest_has_scripts(&manifest) {
                        warnings.push("Usa scripts; requiere experimentos habilitados".to_string());
                    }
                    if let (Some(min), Some(server)) =
                        (&manifest.header.min_engine_version, &server_version)
                    {
                        if version_vec_gt(min, server) {
                            warnings.push(format!(
                                "Pide Minecraft {} o superior (servidor {})",
                                version_vec_to_string(min),
                                version_vec_to_string(server)
                            ));
                        }
                    }

                    let active_in_current = if expected_type == "behavior_pack" {
                        cur_bp.contains(&uuid)
                    } else {
                        cur_rp.contains(&uuid)
                    };

                    let icon = dir.join("pack_icon.png");
                    addons.push(InstalledAddon {
                        uuid: uuid.clone(),
                        name: manifest.header.name.clone(),
                        version,
                        addon_type,
                        folder_path: dir.to_string_lossy().to_string(),
                        folder_name,
                        icon_path: if icon.exists() {
                            Some(icon.to_string_lossy().to_string())
                        } else {
                            None
                        },
                        active_worlds: active_worlds.get(&uuid).cloned().unwrap_or_default(),
                        active_in_current,
                        installed: true,
                        broken: false,
                        problem: None,
                        duplicate_uuid: false,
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
                            .map(|v| version_vec_to_string(v)),
                        has_scripts: manifest_has_scripts(&manifest),
                        warnings,
                        internal,
                    });
                }
                None => {
                    let internal = classification_is_internal(
                        "",
                        &folder_name,
                        None,
                        &official_uuids,
                        &overrides,
                        &app_origins,
                    );
                    addons.push(InstalledAddon {
                    uuid: String::new(),
                    name: folder_name.clone(),
                    version: String::new(),
                    addon_type: expected_type.to_string(),
                    folder_path: dir.to_string_lossy().to_string(),
                    folder_name,
                    icon_path: None,
                    active_worlds: Vec::new(),
                    active_in_current: false,
                    installed: true,
                    broken: true,
                    problem: Some("manifest.json no encontrado o inválido".to_string()),
                    duplicate_uuid: false,
                    dependencies: Vec::new(),
                    min_engine_version: None,
                    has_scripts: false,
                    warnings: Vec::new(),
                    internal,
                });
                }
            }
        }
    }

    // Duplicate UUIDs
    for addon in &mut addons {
        if !addon.uuid.is_empty() && uuid_count.get(&addon.uuid).copied().unwrap_or(0) > 1 {
            addon.duplicate_uuid = true;
            addon
                .warnings
                .push("UUID duplicado: hay más de una carpeta con este mismo paquete".to_string());
        }
    }

    // Missing dependencies
    let known: HashSet<String> = addons
        .iter()
        .filter(|a| !a.uuid.is_empty())
        .map(|a| a.uuid.clone())
        .collect();
    for addon in &mut addons {
        for dep in &addon.dependencies {
            if !known.contains(dep) {
                addon
                    .warnings
                    .push(format!("Dependencia no instalada: {}", dep));
            }
        }
    }

    // Active packs whose folder no longer exists
    for (uuid, worlds) in &active_worlds {
        if !known.contains(uuid) {
            addons.push(InstalledAddon {
                uuid: uuid.clone(),
                name: "(paquete activo sin carpeta)".to_string(),
                version: String::new(),
                addon_type: "unknown".to_string(),
                folder_path: String::new(),
                folder_name: String::new(),
                icon_path: None,
                active_worlds: worlds.clone(),
                active_in_current: cur_bp.contains(uuid) || cur_rp.contains(uuid),
                installed: false,
                broken: true,
                problem: Some("Está activado en un mundo pero su carpeta ya no existe".to_string()),
                duplicate_uuid: false,
                dependencies: Vec::new(),
                min_engine_version: None,
                has_scripts: false,
                warnings: Vec::new(),
                internal: classification_is_internal(
                    uuid,
                    "",
                    None,
                    &official_uuids,
                    &overrides,
                    &app_origins,
                ),
            });
        }
    }

    addons
}

/// Activate/deactivate an already-installed pack in a world.
pub fn set_installed_addon_active(
    server_dir: &Path,
    uuid: &str,
    addon_type: &str,
    active: bool,
    world_name: Option<&str>,
) -> Result<()> {
    let level = world_name
        .map(str::to_string)
        .or_else(|| current_world_name(server_dir))
        .ok_or_else(|| anyhow::anyhow!("No hay mundo activo (level-name) en server.properties"))?;

    let world_dir = server_dir.join("worlds").join(&level);
    if !world_dir.exists() {
        anyhow::bail!("El mundo '{}' no existe en worlds/", level);
    }

    let version = scan_installed_addons(server_dir)
        .into_iter()
        .find(|a| a.uuid == uuid)
        .map(|a| a.version)
        .unwrap_or_else(|| "1.0.0".to_string());

    // Small backup of the JSONs only (toggling is reversible).
    let backup_dir = get_backups_dir().join("addons").join(format!(
        "activate_{}",
        chrono::Utc::now().format("%Y%m%d_%H%M%S")
    ));
    let _ = fs::create_dir_all(&backup_dir);
    for file in ["world_behavior_packs.json", "world_resource_packs.json"] {
        let src = world_dir.join(file);
        if src.exists() {
            let _ = fs::copy(&src, backup_dir.join(file));
        }
    }

    if addon_type == "behavior_pack" || addon_type == "both" {
        write_pack_json(
            &world_dir.join("world_behavior_packs.json"),
            uuid,
            &version,
            active,
        )?;
    }
    if addon_type == "resource_pack" || addon_type == "both" {
        write_pack_json(
            &world_dir.join("world_resource_packs.json"),
            uuid,
            &version,
            active,
        )?;
    }

    Ok(())
}

pub fn trash_addons_dir() -> PathBuf {
    get_local_app_data().join("trash").join("addons")
}

// ------------------------------------------------------- pack priority

fn resolve_world_dir(
    server_dir: &Path,
    world_name: Option<&str>,
) -> Result<(String, PathBuf)> {
    let level = world_name
        .map(str::to_string)
        .or_else(|| current_world_name(server_dir))
        .ok_or_else(|| anyhow::anyhow!("No hay mundo activo (level-name) en server.properties"))?;
    let world_dir = server_dir.join("worlds").join(&level);
    if !world_dir.exists() {
        anyhow::bail!("El mundo '{}' no existe en worlds/", level);
    }
    Ok((level, world_dir))
}

fn active_pack_file(kind: &str) -> Result<&'static str> {
    match kind {
        "behavior" | "behavior_pack" => Ok("world_behavior_packs.json"),
        "resource" | "resource_pack" => Ok("world_resource_packs.json"),
        other => anyhow::bail!("Tipo de pack invalido: {}", other),
    }
}

fn build_active_packs(
    world_dir: &Path,
    kind: &str,
    addons: &[InstalledAddon],
) -> Result<Vec<ActivePack>> {
    let file = active_pack_file(kind)?;
    let path = world_dir.join(file);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(&path)?;
    let values: Vec<serde_json::Value> = serde_json::from_str(&content)
        .with_context(|| format!("{} no contiene una lista JSON valida", file))?;

    let mut result = Vec::new();
    for (position, value) in values.iter().enumerate() {
        let uuid = value
            .get("pack_id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let version = value
            .get("version")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        let found = addons
            .iter()
            .find(|a| !uuid.is_empty() && a.uuid.eq_ignore_ascii_case(&uuid));
        result.push(ActivePack {
            uuid,
            name: found
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "(pack sin carpeta)".to_string()),
            version,
            folder_name: found.map(|a| a.folder_name.clone()).unwrap_or_default(),
            internal: found.map(|a| a.internal).unwrap_or(false),
            position,
        });
    }
    Ok(result)
}

/// Active packs of the active world, in the exact JSON order (index 0 is the
/// highest priority in Bedrock).
pub fn get_active_packs(
    server_dir: &Path,
    world_name: Option<&str>,
) -> Result<ActivePacksInfo> {
    let (world, world_dir) = resolve_world_dir(server_dir, world_name)?;
    let addons = scan_installed_addons(server_dir);
    Ok(ActivePacksInfo {
        world,
        behavior: build_active_packs(&world_dir, "behavior", &addons)?,
        resource: build_active_packs(&world_dir, "resource", &addons)?,
    })
}

/// Move one active pack up (-1) or down (+1), backing up the JSON first.
/// The entries themselves are only reordered, so UUID/version are preserved.
pub fn move_active_pack(
    server_dir: &Path,
    kind: &str,
    uuid: &str,
    delta: i32,
) -> Result<PackOrderResult> {
    let (world, world_dir) = resolve_world_dir(server_dir, None)?;
    let file = active_pack_file(kind)?;
    let path = world_dir.join(file);
    if !path.exists() {
        anyhow::bail!("El mundo '{}' no tiene {}", world, file);
    }

    let content = fs::read_to_string(&path)?;
    let mut values: Vec<serde_json::Value> = serde_json::from_str(&content)
        .with_context(|| format!("{} no contiene una lista JSON valida", file))?;

    let index = values
        .iter()
        .position(|value| {
            value
                .get("pack_id")
                .and_then(|v| v.as_str())
                .map(|id| id.eq_ignore_ascii_case(uuid))
                .unwrap_or(false)
        })
        .ok_or_else(|| anyhow::anyhow!("El pack no esta activo en el mundo actual"))?;

    let target = index as i64 + delta as i64;
    if target < 0 || target >= values.len() as i64 {
        anyhow::bail!("El pack ya esta en el extremo de la lista");
    }
    values.swap(index, target as usize);

    let backup_dir = get_backups_dir().join("addons").join(format!(
        "pack_order_{}_{}",
        chrono::Utc::now().format("%Y%m%d_%H%M%S_%3f"),
        kind
    ));
    fs::create_dir_all(&backup_dir)?;
    let backup_file = backup_dir.join(file);
    fs::copy(&path, &backup_file)?;

    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_string_pretty(&values)?)?;
    fs::rename(&temp, &path)?;

    let addons = scan_installed_addons(server_dir);
    Ok(PackOrderResult {
        world,
        behavior: build_active_packs(&world_dir, "behavior", &addons)?,
        resource: build_active_packs(&world_dir, "resource", &addons)?,
        backup_path: backup_file.to_string_lossy().to_string(),
        restart_required: true,
    })
}


/// Move a pack folder to the app trash so uninstalling is undoable.
pub fn move_addon_to_trash(folder: &Path, uuid: &str) -> Result<PathBuf> {
    let root = trash_addons_dir();
    fs::create_dir_all(&root)?;

    let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let base = folder
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("pack");
    let mut dest = root.join(format!("{}_{}", stamp, base));
    let mut n = 2;
    while dest.exists() {
        dest = root.join(format!("{}_{}_{}", stamp, base, n));
        n += 1;
    }

    if fs::rename(folder, &dest).is_err() {
        copy_dir_all(folder, &dest)?;
        fs::remove_dir_all(folder)?;
    }

    let meta = serde_json::json!({
        "uuid": uuid,
        "name": base,
        "original_path": folder.to_string_lossy(),
        "deleted_at": chrono::Utc::now().to_rfc3339(),
    });
    let meta_path = root.join(format!(
        "{}.meta.json",
        dest.file_name().unwrap().to_string_lossy()
    ));
    fs::write(meta_path, serde_json::to_string_pretty(&meta)?)?;

    Ok(dest)
}

pub fn list_addon_trash() -> Vec<TrashEntry> {
    let root = trash_addons_dir();
    let mut entries = Vec::new();
    let Ok(dir) = fs::read_dir(&root) else {
        return entries;
    };

    for entry in dir.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let meta_path = path.with_file_name(format!(
            "{}.meta.json",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
        let Ok(content) = fs::read_to_string(&meta_path) else {
            continue;
        };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&content) else {
            continue;
        };
        entries.push(TrashEntry {
            path: path.to_string_lossy().to_string(),
            name: meta
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            uuid: meta
                .get("uuid")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            original_path: meta
                .get("original_path")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            deleted_at: meta
                .get("deleted_at")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
        });
    }

    entries
}

pub fn restore_addon_from_trash(trash_path: &Path) -> Result<()> {
    let meta_path = trash_path.with_file_name(format!(
        "{}.meta.json",
        trash_path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let content = fs::read_to_string(&meta_path)?;
    let meta: serde_json::Value = serde_json::from_str(&content)?;
    let original = meta
        .get("original_path")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("Metadatos de papelera incompletos"))?;
    let original = PathBuf::from(original);

    if original.exists() {
        anyhow::bail!("Ya existe una carpeta en {}", original.display());
    }
    if let Some(parent) = original.parent() {
        fs::create_dir_all(parent)?;
    }

    if fs::rename(trash_path, &original).is_err() {
        copy_dir_all(trash_path, &original)?;
        fs::remove_dir_all(trash_path)?;
    }
    let _ = fs::remove_file(meta_path);

    Ok(())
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

#[cfg(test)]
mod addon_tests {
    use super::*;
    use std::io::Write;
    use zip::write::FileOptions;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("tonanzi_{}_{}", name, Uuid::new_v4()))
    }

    fn make_zip(path: &Path, entries: &[(&str, &str)]) {
        let file = fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, body) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    fn manifest(uuid: &str, version: &str, module: &str, name: &str) -> String {
        format!(
            r#"{{
              // comentario real de un pack
              "format_version": 2,
              "header": {{
                "name": "{name}",
                "uuid": "{uuid}",
                "version": [{version}],
                "min_engine_version": [1, 21, 0],
              }},
              "modules": [{{ "type": "{module}", "uuid": "{}-mod", "version": [{version}] }}],
            }}"#,
            uuid,
            version = version.replace('.', ", ")
        )
    }

    #[test]
    fn tolerant_json_accepts_bom_comments_and_trailing_commas() {
        let raw = "\u{feff}{ \"a\": 1, // x\n \"b\": [1,2,], }";
        let cleaned = tolerant_json(raw);
        let value: serde_json::Value = serde_json::from_str(&cleaned).unwrap();
        assert_eq!(value["a"], 1);
        assert_eq!(value["b"][1], 2);
    }

    #[test]
    fn extract_rejects_traversal_and_absolute_paths() {
        let dir = tmp("zip");
        fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.zip");
        make_zip(&bad, &[("../evil.txt", "x")]);
        assert!(extract_zip_safe(&bad, &dir.join("out")).is_err());

        let absolute = dir.join("absolute.zip");
        make_zip(&absolute, &[("/evil.txt", "x")]);
        assert!(extract_zip_safe(&absolute, &dir.join("out2")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_update_scan_and_trash() {
        let root = tmp("addon_server");
        let server = root.join("server");
        let world = server.join("worlds").join("TestWorld");
        fs::create_dir_all(&world).unwrap();
        fs::write(world.join("level.dat"), b"fake").unwrap();
        fs::write(
            server.join("server.properties"),
            "level-name=TestWorld\nserver-port=19132\n",
        )
        .unwrap();
        fs::create_dir_all(server.join("behavior_packs")).unwrap();
        fs::create_dir_all(server.join("resource_packs")).unwrap();

        let backups_root = get_backups_dir().join("addons");
        let before: std::collections::HashSet<PathBuf> = fs::read_dir(&backups_root)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();

        let bp_uuid = Uuid::new_v4().to_string();
        let rp_uuid = Uuid::new_v4().to_string();
        let archive = root.join("pack.mcaddon");
        make_zip(
            &archive,
            &[
                (
                    "BP/manifest.json",
                    &manifest(&bp_uuid, "1.0.0", "data", "pack.name"),
                ),
                ("BP/texts/en_US.lang", "pack.name=Mi Pack de Prueba\n"),
                (
                    "RP/manifest.json",
                    &manifest(&rp_uuid, "1.0.0", "resources", "pack.name"),
                ),
                ("RP/texts/en_US.lang", "pack.name=Mi Pack de Prueba\n"),
                ("Stray/readme.txt", "contenido extra en la raiz"),
            ],
        );

        let results = install_addon_archive(&archive, &server).unwrap();
        assert_eq!(results.iter().filter(|r| r.success).count(), 2);
        assert!(
            server
                .join("behavior_packs")
                .join("Mi Pack de Prueba")
                .exists()
        );
        assert!(
            server
                .join("resource_packs")
                .join("Mi Pack de Prueba")
                .exists()
        );

        let bp_json = fs::read_to_string(world.join("world_behavior_packs.json")).unwrap();
        assert!(bp_json.contains(&bp_uuid));
        let rp_json = fs::read_to_string(world.join("world_resource_packs.json")).unwrap();
        assert!(rp_json.contains(&rp_uuid));

        let scanned = scan_installed_addons(&server);
        assert_eq!(scanned.len(), 2);
        assert!(scanned.iter().all(|a| a.active_in_current));
        assert!(scanned.iter().any(|a| a.name == "Mi Pack de Prueba"));

        // Update: same UUID, new version -> no duplicate folder, JSON gets new version.
        let update = root.join("pack_v2.mcaddon");
        make_zip(
            &update,
            &[
                (
                    "BP/manifest.json",
                    &manifest(&bp_uuid, "1.0.1", "data", "pack.name"),
                ),
                ("BP/texts/en_US.lang", "pack.name=Mi Pack de Prueba\n"),
                (
                    "RP/manifest.json",
                    &manifest(&rp_uuid, "1.0.1", "resources", "pack.name"),
                ),
                ("RP/texts/en_US.lang", "pack.name=Mi Pack de Prueba\n"),
            ],
        );
        let updated = install_addon_archive(&update, &server).unwrap();
        let warnings: String = updated
            .iter()
            .flat_map(|r| r.warnings.clone())
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(warnings.contains("1.0.0"));
        assert!(warnings.contains("1.0.1"));
        assert_eq!(
            fs::read_dir(server.join("behavior_packs")).unwrap().count(),
            1
        );
        assert_eq!(
            fs::read_dir(server.join("resource_packs")).unwrap().count(),
            1
        );
        let bp_json = fs::read_to_string(world.join("world_behavior_packs.json")).unwrap();
        assert!(
            bp_json.contains("1,\n      0,\n      1")
                || bp_json.contains("[1, 0, 1]")
                || bp_json.contains("1, 0, 1")
        );

        // Bad archives: no manifest and corrupt zip.
        let no_manifest = root.join("nomanifest.zip");
        make_zip(&no_manifest, &[("readme.txt", "hola")]);
        assert!(install_addon_archive(&no_manifest, &server).is_err());

        let corrupt = root.join("corrupt.zip");
        fs::write(&corrupt, b"not a zip").unwrap();
        assert!(install_addon_archive(&corrupt, &server).is_err());

        // Trash round-trip.
        let folder = server.join("behavior_packs").join("Mi Pack de Prueba");
        let trashed = move_addon_to_trash(&folder, &bp_uuid).unwrap();
        assert!(!folder.exists());
        assert!(list_addon_trash().iter().any(|e| e.uuid == bp_uuid));
        restore_addon_from_trash(&trashed).unwrap();
        assert!(folder.exists());

        // Clean the backups this test created and the fake server.
        if let Ok(entries) = fs::read_dir(&backups_root) {
            for entry in entries.flatten() {
                if !before.contains(&entry.path()) {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pack_order_is_written_with_backup_and_versions() {
        let root = tmp("pack_order");
        let server = root.join("server");
        let world = server.join("worlds").join("OrderWorld");
        fs::create_dir_all(&world).unwrap();
        fs::write(world.join("level.dat"), b"fake").unwrap();
        fs::write(
            server.join("server.properties"),
            "level-name=OrderWorld\nserver-port=19132\n",
        )
        .unwrap();

        let bp_a = Uuid::new_v4().to_string();
        let bp_b = Uuid::new_v4().to_string();
        for (uuid, folder) in [(&bp_a, "Pack A"), (&bp_b, "Pack B")] {
            let dir = server.join("behavior_packs").join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("manifest.json"),
                manifest(uuid, "1.2.3", "data", "pack.name"),
            )
            .unwrap();
        }

        fs::write(
            world.join("world_behavior_packs.json"),
            format!(
                r#"[{{"pack_id":"{}","version":[1,2,3]}},{{"pack_id":"{}","version":[4,5,6]}}]"#,
                bp_a, bp_b
            ),
        )
        .unwrap();

        let before = get_active_packs(&server, None).unwrap();
        assert_eq!(before.world, "OrderWorld");
        assert_eq!(before.behavior[0].uuid, bp_a);
        assert_eq!(before.behavior[1].uuid, bp_b);

        let moved = move_active_pack(&server, "behavior", &bp_b, -1).unwrap();
        assert!(moved.restart_required);
        assert!(Path::new(&moved.backup_path).exists());
        assert_eq!(moved.behavior[0].uuid, bp_b);
        assert_eq!(moved.behavior[1].uuid, bp_a);

        let written: Vec<serde_json::Value> = serde_json::from_str(
            &fs::read_to_string(world.join("world_behavior_packs.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(written[0]["pack_id"], serde_json::json!(bp_b));
        assert_eq!(written[0]["version"], serde_json::json!([4, 5, 6]));
        assert_eq!(written[1]["pack_id"], serde_json::json!(bp_a));
        assert_eq!(written[1]["version"], serde_json::json!([1, 2, 3]));

        // Already at the top: must not corrupt or reorder anything.
        assert!(move_active_pack(&server, "behavior", &bp_b, -1).is_err());

        if let Some(backup_dir) = Path::new(&moved.backup_path).parent() {
            let _ = fs::remove_dir_all(backup_dir);
        }
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod real_server_tests {
    use super::*;

    #[test]
    fn scan_real_server_read_only() {
        let server = Path::new(r"C:\Users\Usuario\Downloads\bedrock-server-1.26.66.11231");
        if !server.exists() {
            eprintln!("servidor real no disponible, prueba omitida");
            return;
        }
        let addons = scan_installed_addons(server);
        let ok = addons.iter().filter(|a| !a.broken).count();
        let broken = addons.iter().filter(|a| a.broken).count();
        for b in addons.iter().filter(|a| a.broken) {
            eprintln!("ROTO: {} -> {:?}", b.folder_name, b.problem);
        }
        eprintln!(
            "packs detectados: {} (validos {}, con manifest invalido {})",
            addons.len(),
            ok,
            broken
        );
        let named: Vec<_> = addons
            .iter()
            .filter(|a| !a.broken)
            .take(5)
            .map(|a| format!("{} {}", a.name, a.version))
            .collect();
        eprintln!("ejemplos: {:?}", named);

        let internal = addons.iter().filter(|a| a.internal).count();
        let external = addons.len() - internal;
        eprintln!("clasificacion real: internos {}, externos {}", internal, external);
        assert!(
            addons
                .iter()
                .any(|a| a.folder_name == "vanilla" && a.internal),
            "el pack vanilla real debe quedar en Internos"
        );
        assert!(
            addons
                .iter()
                .any(|a| a.folder_name.starts_with("chemistry") && a.internal),
            "los packs chemistry reales deben quedar en Internos"
        );

        assert!(ok > 10, "deberia detectar los packs reales del servidor");
    }
}
