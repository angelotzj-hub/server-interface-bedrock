use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MANIFEST_NAME: &str = "__server_bedrock_interface_manifest__.json";
const BUFFER_SIZE: usize = 64 * 1024;

#[derive(Debug, Serialize, Deserialize)]
struct BackupManifest {
    version: u8,
    files: Vec<ManifestFile>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ManifestFile {
    path: String,
    size_bytes: u64,
    sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArchiveVerification {
    pub archive_size_bytes: u64,
    pub uncompressed_size_bytes: u64,
    pub file_count: usize,
    pub archive_sha256: String,
}

pub fn create_archive(source: &Path, destination: &Path) -> Result<ArchiveVerification, String> {
    if !source.exists() {
        return Err(format!("La ruta de origen no existe: {}", source.display()));
    }
    if destination.exists() {
        return Err(format!(
            "El archivo de destino ya existe: {}",
            destination.display()
        ));
    }

    let parent = destination
        .parent()
        .ok_or_else(|| "El archivo de backup debe tener una carpeta de destino".to_string())?;
    fs::create_dir_all(parent).map_err(|error| {
        format!(
            "No se pudo crear la carpeta de backup {}: {error}",
            parent.display()
        )
    })?;

    let temporary = destination.with_extension("zip.tmp");
    if temporary.exists() {
        return Err(format!(
            "Existe un archivo temporal de backup que requiere revisión: {}",
            temporary.display()
        ));
    }

    let result = create_archive_file(source, &temporary).and_then(|_| {
        let verification = verify_archive(&temporary)?;
        fs::rename(&temporary, destination).map_err(|error| {
            format!(
                "No se pudo finalizar el backup {}: {error}",
                destination.display()
            )
        })?;
        Ok(verification)
    });

    if result.is_err() && temporary.exists() {
        fs::remove_file(&temporary).map_err(|error| {
            format!(
                "Falló el backup y no se pudo retirar el temporal {}: {error}",
                temporary.display()
            )
        })?;
    }

    result
}

fn create_archive_file(source: &Path, destination: &Path) -> Result<(), String> {
    let source_metadata = fs::symlink_metadata(source)
        .map_err(|error| format!("No se pudo inspeccionar el origen: {error}"))?;
    if source_metadata.file_type().is_symlink() {
        return Err("No se permiten enlaces simbólicos en un backup".to_string());
    }
    let source_is_dir = source_metadata.is_dir();
    if !source_is_dir && !source_metadata.is_file() {
        return Err("El origen debe ser un archivo o una carpeta normal".to_string());
    }

    let file = File::create(destination)
        .map_err(|error| format!("No se pudo crear el ZIP temporal: {error}"))?;
    let mut writer = ZipWriter::new(file);
    let options = FileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut files = Vec::new();

    if source_is_dir {
        for item in WalkDir::new(source).follow_links(false) {
            let item = item.map_err(|error| format!("No se pudo recorrer el origen: {error}"))?;
            let path = item.path();
            if path == source {
                continue;
            }
            if item.file_type().is_symlink() {
                return Err(format!(
                    "No se permiten enlaces simbólicos en un backup: {}",
                    path.display()
                ));
            }
            let archive_path = relative_archive_path(
                path.strip_prefix(source)
                    .map_err(|error| format!("Ruta de origen inconsistente: {error}"))?,
            )?;
            if archive_path == MANIFEST_NAME {
                return Err(format!(
                    "La carpeta de origen contiene el nombre reservado {MANIFEST_NAME}"
                ));
            }

            if item.file_type().is_dir() {
                writer
                    .add_directory(format!("{archive_path}/"), options)
                    .map_err(|error| format!("No se pudo añadir una carpeta al ZIP: {error}"))?;
            } else if item.file_type().is_file() {
                files.push(write_file_entry(&mut writer, path, archive_path, options)?);
            } else {
                return Err(format!(
                    "Tipo de archivo no compatible con backups: {}",
                    path.display()
                ));
            }
        }
    } else {
        let archive_path = relative_archive_path(Path::new(
            source
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| "El nombre del archivo de origen no es válido".to_string())?,
        ))?;
        if archive_path == MANIFEST_NAME {
            return Err(format!(
                "El archivo de origen usa el nombre reservado {MANIFEST_NAME}"
            ));
        }
        files.push(write_file_entry(
            &mut writer,
            source,
            archive_path,
            options,
        )?);
    }

    files.sort_by(|left, right| left.path.cmp(&right.path));
    let manifest = BackupManifest { version: 1, files };
    let serialized = serde_json::to_vec(&manifest)
        .map_err(|error| format!("No se pudo serializar el manifiesto SHA-256: {error}"))?;
    writer
        .start_file(MANIFEST_NAME, options)
        .map_err(|error| format!("No se pudo añadir el manifiesto al ZIP: {error}"))?;
    writer
        .write_all(&serialized)
        .map_err(|error| format!("No se pudo escribir el manifiesto al ZIP: {error}"))?;

    let file = writer
        .finish()
        .map_err(|error| format!("No se pudo cerrar el ZIP: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("No se pudo sincronizar el ZIP en disco: {error}"))?;
    Ok(())
}

fn write_file_entry(
    writer: &mut ZipWriter<File>,
    source: &Path,
    archive_path: String,
    options: FileOptions,
) -> Result<ManifestFile, String> {
    let mut input = File::open(source)
        .map_err(|error| format!("No se pudo leer {}: {error}", source.display()))?;
    writer
        .start_file(&archive_path, options)
        .map_err(|error| format!("No se pudo añadir {archive_path} al ZIP: {error}"))?;

    let mut hasher = Sha256::new();
    let mut size_bytes = 0u64;
    let mut buffer = vec![0u8; BUFFER_SIZE];
    loop {
        let read = input
            .read(&mut buffer)
            .map_err(|error| format!("No se pudo leer {}: {error}", source.display()))?;
        if read == 0 {
            break;
        }
        writer
            .write_all(&buffer[..read])
            .map_err(|error| format!("No se pudo comprimir {archive_path}: {error}"))?;
        hasher.update(&buffer[..read]);
        size_bytes += read as u64;
    }

    Ok(ManifestFile {
        path: archive_path,
        size_bytes,
        sha256: to_hex(&hasher.finalize()),
    })
}

pub fn verify_archive(path: &Path) -> Result<ArchiveVerification, String> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("No se pudo consultar el ZIP {}: {error}", path.display()))?;
    if !metadata.is_file() {
        return Err("La ruta del backup comprimido no es un archivo".to_string());
    }

    let file = File::open(path)
        .map_err(|error| format!("No se pudo abrir el ZIP {}: {error}", path.display()))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("El ZIP no es válido: {error}"))?;
    let manifest = {
        let manifest_file = archive
            .by_name(MANIFEST_NAME)
            .map_err(|error| format!("Falta el manifiesto SHA-256 del backup: {error}"))?;
        serde_json::from_reader::<_, BackupManifest>(manifest_file)
            .map_err(|error| format!("El manifiesto SHA-256 no es válido: {error}"))?
    };
    if manifest.version != 1 {
        return Err(format!(
            "Versión de manifiesto no compatible: {}",
            manifest.version
        ));
    }

    let mut expected = BTreeMap::new();
    for item in manifest.files {
        if !is_safe_archive_path(&item.path) {
            return Err(format!(
                "Ruta no segura en el manifiesto del backup: {}",
                item.path
            ));
        }
        if expected.insert(item.path.clone(), item).is_some() {
            return Err("El manifiesto contiene rutas duplicadas".to_string());
        }
    }

    let mut seen = HashSet::new();
    let mut total_bytes = 0u64;
    let mut file_count = 0usize;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("No se pudo leer una entrada del ZIP: {error}"))?;
        let name = entry.name().to_string();
        let path_name = name.trim_end_matches('/');
        if name != MANIFEST_NAME && !is_safe_archive_path(path_name) {
            return Err(format!("Ruta no segura dentro del ZIP: {name}"));
        }
        if !seen.insert(name.clone()) {
            return Err(format!("El ZIP contiene una ruta duplicada: {name}"));
        }
        if entry
            .unix_mode()
            .map(|mode| mode & 0o170000 == 0o120000)
            .unwrap_or(false)
        {
            return Err(format!(
                "No se permiten enlaces simbólicos en el ZIP: {name}"
            ));
        }
        if entry.is_dir() || name == MANIFEST_NAME {
            continue;
        }

        let expected_file = expected
            .remove(&name)
            .ok_or_else(|| format!("El ZIP contiene un archivo sin manifiesto: {name}"))?;
        let mut hasher = Sha256::new();
        let mut size_bytes = 0u64;
        let mut buffer = vec![0u8; BUFFER_SIZE];
        loop {
            let read = entry
                .read(&mut buffer)
                .map_err(|error| format!("No se pudo leer {name} del ZIP: {error}"))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            size_bytes += read as u64;
        }
        let digest = to_hex(&hasher.finalize());
        if size_bytes != expected_file.size_bytes || digest != expected_file.sha256 {
            return Err(format!(
                "Falló la integridad SHA-256 de {name}: tamaño esperado {}, recibido {}",
                expected_file.size_bytes, size_bytes
            ));
        }
        total_bytes += size_bytes;
        file_count += 1;
    }

    if !expected.is_empty() {
        return Err(format!(
            "Faltan {} archivos declarados en el manifiesto",
            expected.len()
        ));
    }

    Ok(ArchiveVerification {
        archive_size_bytes: metadata.len(),
        uncompressed_size_bytes: total_bytes,
        file_count,
        archive_sha256: sha256_file(path)?,
    })
}

pub fn extract_verified_archive(archive_path: &Path, destination: &Path) -> Result<(), String> {
    verify_archive(archive_path)?;
    if destination.exists() {
        let is_empty = fs::read_dir(destination)
            .map_err(|error| format!("No se pudo inspeccionar el destino: {error}"))?
            .next()
            .is_none();
        if !is_empty {
            return Err(format!(
                "El destino de extracción no está vacío: {}",
                destination.display()
            ));
        }
    } else {
        fs::create_dir_all(destination)
            .map_err(|error| format!("No se pudo crear el destino de extracción: {error}"))?;
    }

    let file =
        File::open(archive_path).map_err(|error| format!("No se pudo abrir el ZIP: {error}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("El ZIP no es válido: {error}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("No se pudo leer una entrada del ZIP: {error}"))?;
        let name = entry.name().to_string();
        if name == MANIFEST_NAME {
            continue;
        }
        let relative = safe_relative_path(&name)?;
        if entry
            .unix_mode()
            .map(|mode| mode & 0o170000 == 0o120000)
            .unwrap_or(false)
        {
            return Err(format!("No se permiten enlaces simbólicos: {name}"));
        }
        let output = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output)
                .map_err(|error| format!("No se pudo crear {}: {error}", output.display()))?;
            continue;
        }
        let parent = output
            .parent()
            .ok_or_else(|| format!("Ruta de extracción inválida: {name}"))?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("No se pudo crear {}: {error}", parent.display()))?;
        let mut output_file = File::create(&output)
            .map_err(|error| format!("No se pudo extraer {}: {error}", output.display()))?;
        std::io::copy(&mut entry, &mut output_file)
            .map_err(|error| format!("No se pudo extraer {}: {error}", output.display()))?;
    }
    Ok(())
}

fn safe_relative_path(name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    if !is_safe_archive_path(name) {
        return Err(format!("Ruta no segura dentro del ZIP: {name}"));
    }
    Ok(path
        .components()
        .fold(PathBuf::new(), |mut output, component| {
            if let Component::Normal(part) = component {
                output.push(part);
            }
            output
        }))
}

fn is_safe_archive_path(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.contains('\\') {
        return false;
    }
    let path = Path::new(name);
    path.components()
        .all(|component| matches!(component, Component::Normal(_)))
}

fn relative_archive_path(path: &Path) -> Result<String, String> {
    let components = path
        .components()
        .map(|component| match component {
            Component::Normal(part) => part
                .to_str()
                .map(str::to_string)
                .ok_or_else(|| "El backup contiene un nombre de archivo no UTF-8".to_string()),
            _ => Err("El backup contiene una ruta relativa no válida".to_string()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if components.is_empty() {
        return Err("El backup contiene un nombre de archivo vacío".to_string());
    }
    Ok(components.join("/"))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; BUFFER_SIZE];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("No se pudo calcular SHA-256: {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(to_hex(&hasher.finalize()))
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{create_archive, extract_verified_archive, is_safe_archive_path, verify_archive};

    #[test]
    fn archive_round_trip_verifies_hashes_and_restores_bytes() {
        let root = std::env::temp_dir().join(format!(
            "server-bedrock-archive-test-{}",
            uuid::Uuid::new_v4()
        ));
        let source = root.join("source");
        let archive = root.join("source.zip");
        let restored = root.join("restored");
        std::fs::create_dir_all(source.join("nested")).unwrap();
        std::fs::write(source.join("level.dat"), b"level-data-example").unwrap();
        std::fs::write(source.join("nested").join("db.bin"), [0, 1, 2, 255]).unwrap();

        let created = create_archive(&source, &archive).unwrap();
        let verified = verify_archive(&archive).unwrap();
        assert_eq!(created.file_count, 2);
        assert_eq!(verified.uncompressed_size_bytes, 22);
        assert_eq!(verified.archive_sha256, created.archive_sha256);

        extract_verified_archive(&archive, &restored).unwrap();
        assert_eq!(
            std::fs::read(restored.join("level.dat")).unwrap(),
            b"level-data-example"
        );
        assert_eq!(
            std::fs::read(restored.join("nested").join("db.bin")).unwrap(),
            [0, 1, 2, 255]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn archive_paths_reject_traversal_and_absolute_names() {
        assert!(!is_safe_archive_path("../outside"));
        assert!(!is_safe_archive_path("/absolute"));
        assert!(!is_safe_archive_path("nested\\outside"));
        assert!(is_safe_archive_path("nested/file.dat"));
    }
}
