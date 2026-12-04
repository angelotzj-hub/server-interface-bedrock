use crate::database::{get_db_connection, get_server_config, update_server_config};
use crate::models::{AppConfig, ServerConfig};
use crate::utils::get_local_app_data;
use anyhow::{Context, Result};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn get_config(app_handle: AppHandle) -> Result<AppConfig, String> {
    let server_config = get_server_config(&app_handle).map_err(|e| e.to_string())?;
    let playit_config =
        crate::database::get_playit_config(&app_handle).map_err(|e| e.to_string())?;

    // Get additional config from database
    let theme = get_config_value(&app_handle, "theme").unwrap_or("dark".to_string());
    let language = get_config_value(&app_handle, "language").unwrap_or("es".to_string());
    let auto_refresh = get_config_value(&app_handle, "auto_refresh_interval")
        .and_then(|v| v.parse().ok())
        .unwrap_or(5000);
    let show_demo = get_config_value(&app_handle, "show_demo_data")
        .and_then(|v| v.parse().ok())
        .unwrap_or(true);

    Ok(AppConfig {
        server: server_config,
        playit: playit_config,
        theme,
        language,
        auto_refresh_interval: auto_refresh,
        show_demo_data: show_demo,
    })
}

#[tauri::command]
pub async fn set_config(app_handle: AppHandle, key: String, value: String) -> Result<bool, String> {
    set_config_value(&app_handle, &key, &value).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub async fn select_server_directory(app_handle: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar carpeta del servidor Bedrock")
        .pick_folder(move |result| {
            let _ = tx.send(result.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(Some(path)) => Ok(Some(path)),
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_file(
    app_handle: AppHandle,
    filter_name: Option<String>,
    filter_extensions: Option<String>,
    title: Option<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    let mut dialog = app_handle.dialog().file();

    if let Some(t) = title {
        dialog = dialog.set_title(&t);
    }

    if let Some(name) = filter_name {
        if let Some(exts) = filter_extensions {
            let ext_list: Vec<&str> = exts.split(',').map(|s| s.trim()).collect();
            dialog = dialog.add_filter(&name, &ext_list);
        }
    }

    dialog.pick_file(move |result| {
        let _ = tx.send(result.map(|p| p.to_string()));
    });

    match rx.await {
        Ok(Some(path)) => Ok(Some(path)),
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_addon_files(app_handle: AppHandle) -> Result<Vec<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Vec<String>>();
    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar addons (.mcaddon, .mcpack, .zip)")
        .add_filter("Addons de Minecraft", &["mcaddon", "mcpack", "zip"])
        .pick_files(move |result| {
            let paths = result
                .map(|files| files.into_iter().map(|p| p.to_string()).collect())
                .unwrap_or_default();
            let _ = tx.send(paths);
        });

    Ok(rx.await.unwrap_or_default())
}

#[tauri::command]
pub async fn select_directory(
    app_handle: AppHandle,
    title: Option<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    let mut dialog = app_handle.dialog().file();

    if let Some(t) = title {
        dialog = dialog.set_title(&t);
    }

    dialog.pick_folder(move |result| {
        let _ = tx.send(result.map(|p| p.to_string()));
    });

    match rx.await {
        Ok(Some(path)) => Ok(Some(path)),
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_server_executable(app_handle: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar ejecutable del servidor Bedrock")
        .add_filter("Ejecutables", &["exe", "bat"])
        .pick_file(move |result| {
            let _ = tx.send(result.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(Some(path)) => {
            let path_buf = PathBuf::from(&path);
            if !path_buf.exists() {
                return Err("El archivo seleccionado no existe".to_string());
            }
            Ok(Some(path))
        }
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_server_properties(app_handle: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar archivo server.properties")
        .add_filter("Archivos de propiedades", &["properties"])
        .add_filter("Todos los archivos", &["*"])
        .pick_file(move |result| {
            let _ = tx.send(result.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(Some(path)) => {
            let path_buf = PathBuf::from(&path);
            if !path_buf.exists() {
                return Err("El archivo seleccionado no existe".to_string());
            }
            Ok(Some(path))
        }
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_playit_executable(app_handle: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar ejecutable de Playit")
        .add_filter("Ejecutables", &["exe"])
        .pick_file(move |result| {
            let _ = tx.send(result.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(Some(path)) => {
            let path_buf = PathBuf::from(&path);
            if !path_buf.exists() {
                return Err("El archivo seleccionado no existe".to_string());
            }
            Ok(Some(path))
        }
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_backup_file(app_handle: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar archivo de copia de seguridad")
        .add_filter("Todos los archivos", &["*"])
        .pick_file(move |result| {
            let _ = tx.send(result.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(Some(path)) => {
            let path_buf = PathBuf::from(&path);
            if !path_buf.exists() {
                return Err("El archivo seleccionado no existe".to_string());
            }
            Ok(Some(path))
        }
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_mcworld_file(app_handle: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar archivo de mundo (.mcworld)")
        .add_filter("Minecraft World", &["mcworld"])
        .add_filter("Todos los archivos", &["*"])
        .pick_file(move |result| {
            let _ = tx.send(result.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(Some(path)) => {
            let path_buf = PathBuf::from(&path);
            if !path_buf.exists() {
                return Err("El archivo seleccionado no existe".to_string());
            }
            Ok(Some(path))
        }
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn select_world_directory(app_handle: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::oneshot;

    let (tx, rx) = oneshot::channel::<Option<String>>();

    app_handle
        .dialog()
        .file()
        .set_title("Seleccionar carpeta de mundo")
        .pick_folder(move |result| {
            let _ = tx.send(result.map(|p| p.to_string()));
        });

    match rx.await {
        Ok(Some(path)) => Ok(Some(path)),
        Ok(None) | Err(_) => Ok(None),
    }
}

#[tauri::command]
pub async fn update_server_config_cmd(
    app_handle: AppHandle,
    config: ServerConfig,
) -> Result<bool, String> {
    crate::database::update_server_config(&app_handle, &config).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub async fn update_playit_config_cmd(
    app_handle: AppHandle,
    executable_path: String,
) -> Result<bool, String> {
    let mut config = crate::database::get_playit_config(&app_handle).map_err(|e| e.to_string())?;
    config.executable_path = executable_path;
    crate::database::update_playit_config(&app_handle, &config).map_err(|e| e.to_string())?;
    Ok(true)
}

fn get_config_value(app_handle: &AppHandle, key: &str) -> Option<String> {
    if let Ok(conn) = get_db_connection(app_handle) {
        let mut stmt = conn
            .prepare("SELECT value FROM config WHERE key = ?1")
            .ok()?;
        stmt.query_row([key], |row| row.get(0)).ok()
    } else {
        None
    }
}

fn set_config_value(app_handle: &AppHandle, key: &str, value: &str) -> Result<()> {
    let conn = get_db_connection(app_handle)?;

    // Create config table if not exists
    conn.execute(
        "CREATE TABLE IF NOT EXISTS config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
        [],
    )?;

    conn.execute(
        "INSERT OR REPLACE INTO config (key, value) VALUES (?1, ?2)",
        rusqlite::params![key, value],
    )?;

    Ok(())
}

#[tauri::command]
pub async fn get_addons_directory(app_handle: AppHandle) -> Result<String, String> {
    let config = get_server_config(&app_handle).map_err(|e| e.to_string())?;

    if config.server_path.is_empty() {
        let dir = get_local_app_data().join("addons");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir.to_string_lossy().to_string())
    } else {
        let server_dir = PathBuf::from(&config.server_path);
        let addons_dir = server_dir.join("addons");
        std::fs::create_dir_all(&addons_dir).map_err(|e| e.to_string())?;
        Ok(addons_dir.to_string_lossy().to_string())
    }
}

#[tauri::command]
pub async fn get_migration_backup_dir() -> Result<String, String> {
    let dir = crate::utils::get_backups_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn get_desktop_path() -> Result<String, String> {
    let desktop = dirs::desktop_dir().ok_or("Could not find desktop directory")?;
    Ok(desktop.to_string_lossy().to_string())
}
