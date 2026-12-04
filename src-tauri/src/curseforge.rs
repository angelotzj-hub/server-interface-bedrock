use crate::models::{AddonInfo, ImportResult};
use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeCategory {
    pub id: i32,
    pub game_id: i32,
    pub name: String,
    pub slug: String,
    pub url: String,
    pub icon_url: Option<String>,
    pub date_modified: String,
    pub is_class: bool,
    pub class_id: Option<i32>,
    pub parent_category_id: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeMod {
    pub id: i32,
    pub game_id: i32,
    pub name: String,
    pub slug: String,
    pub links: CurseForgeModLinks,
    pub summary: String,
    pub status: i32,
    pub download_count: i64,
    pub is_featured: bool,
    pub primary_category_id: i32,
    pub categories: Vec<CurseForgeCategory>,
    pub authors: Vec<CurseForgeAuthor>,
    pub latest_files: Vec<CurseForgeFile>,
    pub date_created: String,
    pub date_modified: String,
    pub date_released: String,
    pub allow_mod_distribution: bool,
    pub game_popularity_rank: i32,
    pub is_available: bool,
    pub thumbs_up_count: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeModLinks {
    pub website_url: Option<String>,
    pub wiki_url: Option<String>,
    pub issues_url: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeAuthor {
    pub id: i32,
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeFile {
    pub id: i32,
    pub game_id: i32,
    pub mod_id: i32,
    pub is_available: bool,
    pub display_name: String,
    pub file_name: String,
    pub release_type: i32,
    pub file_status: i32,
    pub hash: Option<String>,
    pub file_date: String,
    pub file_length: i64,
    pub download_url: String,
    pub game_versions: Vec<String>,
    pub sortable_game_versions: Vec<CurseForgeGameVersion>,
    pub dependencies: Vec<CurseForgeFileDependency>,
    pub alternate_file_id: Option<i32>,
    pub is_server_pack: bool,
    pub file_fingerprint: i64,
    pub modules: Vec<CurseForgeFileModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeGameVersion {
    pub game_version_name: String,
    pub game_version_type_id: i32,
    pub game_version: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeFileDependency {
    pub mod_id: i32,
    pub relation_type: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeFileModule {
    pub fingerprint: i64,
    pub folder_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeSearchResult {
    pub data: Vec<CurseForgeMod>,
    pub pagination: CurseForgePagination,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgePagination {
    pub index: i32,
    pub page_size: i32,
    pub result_count: i32,
    pub total_count: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurseForgeCategoriesResult {
    pub data: Vec<CurseForgeCategory>,
}

const CURSEFORGE_API_BASE: &str = "https://api.curseforge.com/v1";
const MINECRAFT_GAME_ID: i32 = 432;
const BEDROCK_CATEGORY_ID: i32 = 6; // Behavior Packs / Resource Packs

pub struct CurseForgeClient {
    client: Client,
    api_key: Option<String>,
}

impl CurseForgeClient {
    pub fn new(api_key: Option<String>) -> Self {
        Self {
            client: Client::new(),
            api_key,
        }
    }

    async fn get(&self, endpoint: &str) -> Result<reqwest::Response> {
        let mut request = self
            .client
            .get(format!("{}{}", CURSEFORGE_API_BASE, endpoint));

        if let Some(key) = &self.api_key {
            request = request.header("x-api-key", key);
        }

        request = request.header("Accept", "application/json");

        let response = request.send().await?;
        Ok(response)
    }

    pub async fn get_categories(&self) -> Result<Vec<CurseForgeCategory>> {
        let response = self
            .get(&format!("/game/{}/categories", MINECRAFT_GAME_ID))
            .await?;
        let result: CurseForgeCategoriesResult = response.json().await?;
        Ok(result.data)
    }

    pub async fn search_mods(
        &self,
        query: Option<&str>,
        category_id: Option<i32>,
        game_version: Option<&str>,
        mod_loader_type: Option<i32>,
        sort_field: Option<i32>,
        sort_order: Option<&str>,
        page_size: i32,
        index: i32,
    ) -> Result<CurseForgeSearchResult> {
        let mut url = format!("/mods/search?gameId={}", MINECRAFT_GAME_ID);

        if let Some(q) = query {
            url.push_str(&format!("&searchFilter={}", urlencoding::encode(q)));
        }
        if let Some(cat) = category_id {
            url.push_str(&format!("&categoryId={}", cat));
        }
        if let Some(ver) = game_version {
            url.push_str(&format!("&gameVersion={}", urlencoding::encode(ver)));
        }
        if let Some(loader) = mod_loader_type {
            url.push_str(&format!("&modLoaderType={}", loader));
        }
        if let Some(sort) = sort_field {
            url.push_str(&format!("&sortField={}", sort));
        }
        if let Some(order) = sort_order {
            url.push_str(&format!("&sortOrder={}", order));
        }
        url.push_str(&format!("&pageSize={}", page_size));
        url.push_str(&format!("&index={}", index));

        let response = self.get(&url).await?;
        let result: CurseForgeSearchResult = response.json().await?;
        Ok(result)
    }

    pub async fn get_mod(&self, mod_id: i32) -> Result<CurseForgeMod> {
        let response = self.get(&format!("/mods/{}", mod_id)).await?;
        let result: CurseForgeMod = response.json().await?;
        Ok(result)
    }

    pub async fn get_mod_files(
        &self,
        mod_id: i32,
        game_version: Option<&str>,
    ) -> Result<Vec<CurseForgeFile>> {
        let mut url = format!("/mods/{}/files", mod_id);

        if let Some(ver) = game_version {
            url.push_str(&format!("?gameVersion={}", urlencoding::encode(ver)));
        }

        let response = self.get(&url).await?;
        let result: CurseForgeSearchResult = response.json().await?;
        Ok(result
            .data
            .into_iter()
            .flat_map(|m| m.latest_files)
            .collect())
    }

    pub async fn download_file(&self, file: &CurseForgeFile, dest_dir: &Path) -> Result<PathBuf> {
        let response = self.client.get(&file.download_url).send().await?;
        let bytes = response.bytes().await?;

        let file_name = &file.file_name;
        let dest_path = dest_dir.join(file_name);

        tokio::fs::write(&dest_path, bytes).await?;
        Ok(dest_path)
    }
}

#[tauri::command]
pub async fn curseforge_get_categories(
    app_handle: AppHandle,
) -> Result<Vec<CurseForgeCategory>, String> {
    let client = CurseForgeClient::new(None);
    client.get_categories().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn curseforge_search_mods(
    app_handle: AppHandle,
    query: Option<String>,
    category_id: Option<i32>,
    game_version: Option<String>,
    page_size: Option<i32>,
    index: Option<i32>,
) -> Result<CurseForgeSearchResult, String> {
    let client = CurseForgeClient::new(None);
    client
        .search_mods(
            query.as_deref(),
            category_id,
            game_version.as_deref(),
            None,
            Some(2), // Sort by popularity
            Some("desc"),
            page_size.unwrap_or(20),
            index.unwrap_or(0),
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn curseforge_get_mod(
    app_handle: AppHandle,
    mod_id: i32,
) -> Result<CurseForgeMod, String> {
    let client = CurseForgeClient::new(None);
    client.get_mod(mod_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn curseforge_download_mod(
    app_handle: AppHandle,
    mod_id: i32,
    file_id: i32,
) -> Result<ImportResult, String> {
    let client = CurseForgeClient::new(None);

    // Get mod files to find the specific file
    let files = client
        .get_mod_files(mod_id, None)
        .await
        .map_err(|e| e.to_string())?;
    let file = files
        .into_iter()
        .find(|f| f.id == file_id)
        .ok_or("File not found")?;

    // Download to cache directory
    let cache_dir = crate::utils::get_cache_dir();
    let downloaded_path = client
        .download_file(&file, &cache_dir)
        .await
        .map_err(|e| e.to_string())?;

    // Install the addon into the configured Bedrock server
    let config = crate::database::get_server_config(&app_handle).map_err(|e| e.to_string())?;
    if config.server_path.trim().is_empty() {
        return Err("Configura la carpeta del servidor en Configuración".to_string());
    }
    let server_dir = std::path::PathBuf::from(&config.server_path);
    let results = crate::utils::install_addon_archive(&downloaded_path, &server_dir)
        .map_err(|e| e.to_string())?;

    // Clean up downloaded file
    let _ = tokio::fs::remove_file(&downloaded_path).await;

    let mut first_addon = None;
    let mut warnings = Vec::new();
    let mut any = false;
    let mut last_error = None;
    for result in results {
        any |= result.success;
        warnings.extend(result.warnings);
        if !result.success {
            last_error = result.error;
        }
        if let Some(addon) = result.addon {
            let existing = crate::database::get_all_addons(&app_handle)
                .unwrap_or_default()
                .into_iter()
                .find(|a| a.uuid == addon.uuid);
            if let Some(mut current) = existing {
                current.name = addon.name.clone();
                current.version = addon.version.clone();
                current.addon_type = addon.addon_type.clone();
                current.file_path = addon.file_path.clone();
                current.is_active = addon.is_active;
                let _ = crate::database::update_addon(&app_handle, &current);
            } else {
                let _ = crate::database::add_addon(&app_handle, &addon);
            }
            let _ = app_handle.emit("addon-installed", addon.clone());
            if first_addon.is_none() {
                first_addon = Some(addon);
            }
        }
    }

    Ok(ImportResult {
        success: any,
        addon: first_addon,
        error: if any {
            None
        } else {
            last_error.or_else(|| Some("No se instaló ningún pack válido".to_string()))
        },
        warnings,
    })
}
