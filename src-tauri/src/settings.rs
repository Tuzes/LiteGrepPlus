use litegrep_core::config::{parse_config, save_atomic, AppConfig};
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
#[tauri::command]
pub fn load_config(app: AppHandle) -> Result<Option<AppConfig>, String> {
    let path = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("settings.json");
    match std::fs::read_to_string(path) {
        Ok(s) => parse_config(&s).map(Some).map_err(|e| format!("{e:#}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
#[tauri::command]
pub fn save_config(config: Value, app: AppHandle) -> Result<(), String> {
    let config = parse_config(&config.to_string()).map_err(|e| format!("{e:#}"))?;
    let path = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("settings.json");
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

fn guide_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("guide-progress.json"))
}
#[tauri::command]
pub fn load_guide_progress(app: AppHandle) -> Result<Option<i32>, String> {
    match std::fs::read(guide_path(&app)?) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
#[tauri::command]
pub fn save_guide_progress(app: AppHandle, step: i32) -> Result<(), String> {
    save_atomic(&guide_path(&app)?, &step).map_err(|e| e.to_string())
}
