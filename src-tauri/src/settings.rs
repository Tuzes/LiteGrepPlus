use litegrep_core::config::{parse_config, save_atomic, AppConfig};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

fn state_path(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join(name))
}

fn load_state<T: DeserializeOwned>(app: &AppHandle, name: &str) -> Result<Option<T>, String> {
    match std::fs::read(state_path(app, name)?) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn load_config(app: AppHandle) -> Result<Option<AppConfig>, String> {
    let path = state_path(&app, "settings.json")?;
    match std::fs::read_to_string(path) {
        Ok(s) => parse_config(&s).map(Some).map_err(|e| format!("{e:#}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
#[tauri::command]
pub fn save_config(config: Value, app: AppHandle) -> Result<(), String> {
    let config = parse_config(&config.to_string()).map_err(|e| format!("{e:#}"))?;
    let path = state_path(&app, "settings.json")?;
    save_atomic(&path, &config).map_err(|e| format!("{e:#}"))
}
#[tauri::command]
pub async fn import_config(app: AppHandle) -> Result<Option<AppConfig>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let text = std::fs::read_to_string(file.into_path().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        parse_config(&text).map(Some).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn export_config(config: Value, app: AppHandle) -> Result<bool, String> {
    let config = parse_config(&config.to_string()).map_err(|e| format!("{e:#}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .set_file_name("litegrepplus-settings.json")
            .add_filter("JSON", &["json"])
            .blocking_save_file()
        else {
            return Ok(false);
        };
        save_atomic(&file.into_path().map_err(|e| e.to_string())?, &config)
            .map_err(|e| format!("{e:#}"))?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn load_guide_progress(app: AppHandle) -> Result<Option<i32>, String> {
    load_state(&app, "guide-progress.json")
}
#[tauri::command]
pub fn save_guide_progress(app: AppHandle, step: i32) -> Result<(), String> {
    save_atomic(&state_path(&app, "guide-progress.json")?, &step).map_err(|e| e.to_string())
}

#[derive(Deserialize, Serialize)]
pub struct SearchScope {
    text: String,
    paths: Option<Vec<String>>,
}

#[tauri::command]
pub fn load_search_scope(app: AppHandle) -> Result<Option<SearchScope>, String> {
    load_state(&app, "search-scope.json")
}

#[tauri::command]
pub fn save_search_scope(app: AppHandle, scope: SearchScope) -> Result<(), String> {
    save_atomic(&state_path(&app, "search-scope.json")?, &scope).map_err(|e| e.to_string())
}
