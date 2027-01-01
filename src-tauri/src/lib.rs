pub mod commands;
pub mod db;
pub mod error;
pub mod models;
pub mod services;
pub mod utils;

use db::DbState;
use services::watcher::WatcherState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(DbState::default())
        .manage(WatcherState::default())
        .invoke_handler(tauri::generate_handler![
            // Workspace & settings
            commands::workspace::init_workspace,
            commands::workspace::get_settings,
            commands::workspace::update_settings,
            commands::workspace::backup_workspace,
            commands::workspace::export_json,
            commands::workspace::open_backup_dir,
            // Global external tools
            commands::tools::list_tools,
            commands::tools::save_tool,
            commands::tools::delete_tool,
            commands::tools::detect_local_tools,
            commands::tools::validate_tool_path,
            commands::tools::launch_tool,
            // Projects & modules
            commands::projects::list_projects,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::update_project_modules,
            commands::projects::delete_project,
            // Files & live watcher
            commands::files::watch_project,
            commands::files::unwatch_project,
            commands::files::get_module_path,
            commands::files::open_project_dir,
            commands::files::list_dir,
            commands::files::create_folder,
            commands::files::create_empty_file,
            commands::files::copy_items,
            commands::files::move_items,
            commands::files::duplicate_item,
            commands::files::rename_item,
            commands::files::find_shapefile_companions,
            commands::files::trash_items,
            commands::files::open_default,
            commands::files::reveal_in_explorer,
            commands::files::save_file_note,
            commands::files::list_orphan_notes,
            commands::files::cleanup_orphan_notes,
            commands::files::check_module_entry,
            commands::files::read_image_preview,
            // Code & VCS
            commands::vcs::scan_repos,
            commands::vcs::set_code_scan_mode,
            commands::vcs::get_repo_status,
            commands::vcs::get_repo_log,
            commands::vcs::set_repo_preferred_tool,
            commands::vcs::set_repo_active_vcs,
            commands::vcs::inspect_plain_folder,
            commands::vcs::vcs_init_git,
            commands::vcs::vcs_import_svn,
            commands::vcs::vcs_update_repo,
            commands::vcs::vcs_push_repo,
            commands::vcs::vcs_set_remote,
            commands::vcs::vcs_commit_repo,
            // Global search
            commands::files::global_search,
            // Tasks
            commands::tasks::list_tasks,
            commands::tasks::create_task,
            commands::tasks::update_task,
            commands::tasks::delete_task,
            commands::tasks::reorder_tasks,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ProjectHub");
}
