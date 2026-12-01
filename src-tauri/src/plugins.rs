use litegrep_core::plugins::{Entry, Registry};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub fn list_plugins() -> Result<Vec<Entry>, String> {
    Registry::load()
        .map(|r| r.entries())
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
pub async fn add_plugin(app: AppHandle) -> Result<Option<Vec<Entry>>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("LiteGrep 插件清单", &["json"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        Registry::add(&file.into_path().map_err(|e| e.to_string())?)
            .map(Some)
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn set_plugin_enabled(id: String, enabled: bool) -> Result<Vec<Entry>, String> {
    Registry::set_enabled(&id, enabled).map_err(|e| format!("{e:#}"))
}
#[tauri::command]
pub fn remove_plugin(id: String) -> Result<Vec<Entry>, String> {
    Registry::remove(&id).map_err(|e| format!("{e:#}"))
}
