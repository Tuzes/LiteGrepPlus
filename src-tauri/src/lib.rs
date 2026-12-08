mod commands;
mod plugins;
mod settings;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::Workbench::default())
        .invoke_handler(tauri::generate_handler![
            commands::start_search,
            commands::cancel_search,
            commands::get_groups,
            commands::open_source_file,
            plugins::list_plugins,
            plugins::add_plugin,
            plugins::set_plugin_enabled,
            plugins::remove_plugin,
            commands::get_rows,
            commands::get_row_part,
            commands::get_source_window,
            settings::load_config,
            settings::load_guide_progress,
            settings::save_guide_progress,
            settings::load_search_scope,
            settings::save_search_scope,
            settings::save_config,
            settings::import_config,
            settings::export_config
        ])
        .run(tauri::generate_context!())
        .expect("无法启动 LiteGrep+");
}
