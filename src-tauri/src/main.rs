// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checkpoint;
#[cfg(target_os = "windows")]
mod claude_binary;
#[cfg(not(target_os = "windows"))]
mod claude_binary_unix;
mod claude_binary_common;
mod commands;
mod process;
mod i18n;
mod proxy; // 新增：注册代理模块

use crate::proxy::constants::DATABASE_NAME; 

use checkpoint::state::CheckpointState;
use commands::agents::{
    cleanup_finished_processes, create_agent, delete_agent, execute_agent, export_agent,
    export_agent_to_file, fetch_github_agent_content, fetch_github_agents, get_agent,
    get_agent_run, get_agent_run_with_real_time_metrics, get_claude_binary_path,
    get_live_session_output, get_session_output, get_session_status, import_agent,
    import_agent_from_file, import_agent_from_github, init_database, kill_agent_session,
    list_agent_runs, list_agent_runs_with_metrics, list_agents, list_claude_installations,
    list_running_sessions, load_agent_session_history, set_claude_binary_path, stream_session_output, update_agent, AgentDb,
};
use commands::claude::{
    cancel_claude_execution, check_auto_checkpoint, check_claude_version, cleanup_old_checkpoints,
    clear_checkpoint_manager, continue_claude_code, create_checkpoint, delete_project, execute_claude_code,
    find_claude_md_files, fork_from_checkpoint, get_checkpoint_diff, get_checkpoint_settings,
    get_checkpoint_state_stats, get_claude_session_output, get_claude_settings, get_project_sessions,
    get_recently_modified_files, get_session_timeline, get_system_prompt, list_checkpoints,
    list_directory_contents, list_projects, list_running_claude_sessions, load_session_history,
    open_new_session, read_claude_md_file, restore_checkpoint, resume_claude_code,
    save_claude_md_file, save_claude_settings, save_system_prompt, search_files,
    track_checkpoint_message, track_session_messages, update_checkpoint_settings,
    get_hooks_config, update_hooks_config, validate_hook_command,
    set_custom_claude_path, get_claude_path, clear_custom_claude_path,
    restore_project, list_hidden_projects,
    ClaudeProcessState,
};
use commands::mcp::{
    mcp_add, mcp_add_from_claude_desktop, mcp_add_json, mcp_get, mcp_get_server_status, mcp_list,
    mcp_read_project_config, mcp_remove, mcp_reset_project_choices, mcp_save_project_config,
    mcp_serve, mcp_test_connection,
};

use commands::usage::{
    get_session_stats, get_usage_by_date_range, get_usage_details, get_usage_stats,
    get_today_usage_stats, get_usage_by_api_base_url, get_active_sessions, get_burn_rate_analysis,
};
use commands::about::{
    get_app_version, get_database_path, get_app_info, check_for_updates,
};
use commands::storage::{
    storage_list_tables, storage_read_table, storage_update_row, storage_delete_row,
    storage_insert_row, storage_execute_sql, storage_reset_database,
};
use commands::clipboard::{
    save_clipboard_image,
};
use commands::provider::{
    get_provider_presets, get_current_provider_config, switch_provider_config,
    clear_provider_config, test_provider_connection, add_provider_config,
    update_provider_config, delete_provider_config, get_provider_config,
    detect_current_provider, is_provider_applied, set_backend_language, get_backend_language,
};
use commands::relay_stations::{
    list_relay_stations, get_relay_station, add_relay_station, update_relay_station,
    delete_relay_station, get_station_info, list_station_tokens, add_station_token,
    update_station_token, delete_station_token, get_token_user_info, get_station_logs,
    test_station_connection, api_user_self_groups, toggle_station_token, RelayStationManager,
    load_station_api_endpoints, save_station_config, get_station_config,
    get_config_usage_status, record_config_usage, export_relay_stations, import_relay_stations,
};
use commands::proxy as proxy_commands; // 新增：导入代理命令
use crate::proxy::ProxyManager; // 新增：直接导入ProxyManager
use process::ProcessRegistryState;
use std::sync::Mutex;
use tauri::Manager;

fn main() {
    // Initialize logger
    env_logger::init();

    // Set up a panic hook to log panics instead of crashing
    std::panic::set_hook(Box::new(|panic_info| {
        eprintln!("💥 PANIC OCCURRED: {:?}", panic_info);
        
        // Also write to a panic log file
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("panic.log") 
        {
            use std::io::Write;
            let _ = writeln!(file, "[{}] PANIC: {:?}", 
                chrono::Utc::now().to_rfc3339(), panic_info);
        }
    }));


    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            // Initialize agents database
            let conn = init_database(&app.handle()).expect("Failed to initialize agents database");
            app.manage(AgentDb(Mutex::new(conn)));

            // Initialize relay station manager using the same database connection
            let db_path = app
                .path()
                .app_data_dir()
                .expect("Failed to get app data dir")
                .join("agents.db");
            let relay_conn = rusqlite::Connection::open(&db_path).expect("Failed to open database for relay stations");
            let relay_manager = RelayStationManager::new(std::sync::Arc::new(Mutex::new(relay_conn)))
                .expect("Failed to initialize relay station manager");
            app.manage(Mutex::new(Some(relay_manager)) as Mutex<Option<RelayStationManager>>);

            // Initialize checkpoint state
            let checkpoint_state = CheckpointState::new();

            // Set the Claude directory path
            if let Ok(claude_dir) = dirs::home_dir()
                .ok_or_else(|| "Could not find home directory")
                .and_then(|home| {
                    let claude_path = home.join(".claude");
                    claude_path
                        .canonicalize()
                        .map_err(|_| "Could not find ~/.claude directory")
                })
            {
                let state_clone = checkpoint_state.clone();
                tauri::async_runtime::spawn(async move {
                    state_clone.set_claude_dir(claude_dir).await;
                });
            }

            app.manage(checkpoint_state);

            // Initialize process registry
            app.manage(ProcessRegistryState::default());

            // Initialize Claude process state
            app.manage(ClaudeProcessState::default());
            
            // Initialize proxy state with correct database path
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to get app data dir");
            let proxy_db_path = app_data_dir.join(DATABASE_NAME);

            println!("Initializing proxy with database at: {:?}", proxy_db_path);
            
            // 创建带数据库路径和应用数据目录的ProxyManager
            let proxy_manager = ProxyManager::new_with_db_path_and_app_dir(
                proxy_db_path.to_string_lossy().to_string(),
                app_data_dir
            );
            
            app.manage(std::sync::Arc::new(tokio::sync::Mutex::new(Option::<ProxyManager>::Some(proxy_manager))));
            app.manage(proxy_commands::init_claude_settings_backup_state());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Claude & Project Management
            list_projects,
            get_project_sessions,
            delete_project,
            restore_project,
            list_hidden_projects,
            get_claude_settings,
            open_new_session,
            get_system_prompt,
            check_claude_version,
            save_system_prompt,
            save_claude_settings,
            find_claude_md_files,
            read_claude_md_file,
            save_claude_md_file,
            load_session_history,
            execute_claude_code,
            continue_claude_code,
            resume_claude_code,
            cancel_claude_execution,
            list_running_claude_sessions,
            get_claude_session_output,
            list_directory_contents,
            search_files,
            get_recently_modified_files,
            get_hooks_config,
            update_hooks_config,
            validate_hook_command,
            set_custom_claude_path,
            get_claude_path,
            clear_custom_claude_path,
            
            // Checkpoint Management
            create_checkpoint,
            restore_checkpoint,
            list_checkpoints,
            fork_from_checkpoint,
            get_session_timeline,
            update_checkpoint_settings,
            get_checkpoint_diff,
            track_checkpoint_message,
            track_session_messages,
            check_auto_checkpoint,
            cleanup_old_checkpoints,
            get_checkpoint_settings,
            clear_checkpoint_manager,
            get_checkpoint_state_stats,
            
            // Agent Management
            list_agents,
            create_agent,
            update_agent,
            delete_agent,
            get_agent,
            execute_agent,
            list_agent_runs,
            get_agent_run,
            list_agent_runs_with_metrics,
            get_agent_run_with_real_time_metrics,
            list_running_sessions,
            kill_agent_session,
            get_session_status,
            cleanup_finished_processes,
            get_session_output,
            get_live_session_output,
            stream_session_output,
            load_agent_session_history,
            get_claude_binary_path,
            set_claude_binary_path,
            list_claude_installations,
            export_agent,
            export_agent_to_file,
            import_agent,
            import_agent_from_file,
            fetch_github_agents,
            fetch_github_agent_content,
            import_agent_from_github,
            
            // Usage & Analytics
            get_usage_stats,
            get_today_usage_stats,
            get_usage_by_api_base_url,
            get_usage_by_date_range,
            get_usage_details,
            get_session_stats,
            get_active_sessions,
            get_burn_rate_analysis,
            
            // MCP (Model Context Protocol)
            mcp_add,
            mcp_list,
            mcp_get,
            mcp_remove,
            mcp_add_json,
            mcp_add_from_claude_desktop,
            mcp_serve,
            mcp_test_connection,
            mcp_reset_project_choices,
            mcp_get_server_status,
            mcp_read_project_config,
            mcp_save_project_config,
            
            // Storage Management
            storage_list_tables,
            storage_read_table,
            storage_update_row,
            storage_delete_row,
            storage_insert_row,
            storage_execute_sql,
            storage_reset_database,
            
            // Slash Commands
            commands::slash_commands::slash_commands_list,
            commands::slash_commands::slash_command_get,
            commands::slash_commands::slash_command_save,
            commands::slash_commands::slash_command_delete,
            // Clipboard
            save_clipboard_image,
            
            // Provider Management  
            get_provider_presets,
            get_current_provider_config,
            switch_provider_config,
            clear_provider_config,
            test_provider_connection,
            add_provider_config,
            update_provider_config,
            delete_provider_config,
            get_provider_config,
            detect_current_provider,
            is_provider_applied,
            set_backend_language,
            get_backend_language,
            
            // Relay Station Management
            list_relay_stations,
            get_relay_station,
            add_relay_station,
            update_relay_station,
            delete_relay_station,
            get_station_info,
            list_station_tokens,
            add_station_token,
            update_station_token,
            delete_station_token,
            get_token_user_info,
            get_station_logs,
            test_station_connection,
            api_user_self_groups,
            toggle_station_token,
            load_station_api_endpoints,
            save_station_config,
            get_station_config,
            get_config_usage_status,
            record_config_usage,
            export_relay_stations,
            import_relay_stations,
            
            // Proxy Service Management
            proxy_commands::proxy_start,
            proxy_commands::proxy_stop,
            proxy_commands::proxy_get_status,
            proxy_commands::proxy_get_claude_settings_status,
            proxy_commands::proxy_test_claude_settings,
            proxy_commands::proxy_reload_config,
            proxy_commands::proxy_get_config,
            proxy_commands::proxy_save_config,
            proxy_commands::proxy_add_endpoint,
            proxy_commands::proxy_remove_endpoint,
            proxy_commands::proxy_update_endpoint,
            proxy_commands::proxy_test_endpoint,
            proxy_commands::proxy_import_relay_station,
            proxy_commands::proxy_get_usage_stats,
            proxy_commands::proxy_get_logs,
            proxy_commands::proxy_get_logs_count,
            proxy_commands::proxy_get_realtime_stats,
            proxy_commands::proxy_export_logs,
            proxy_commands::proxy_get_available_models,
            proxy_commands::proxy_get_pre_logs,
            proxy_commands::proxy_get_pre_log_by_id,
            proxy_commands::proxy_cleanup_old_pre_logs,
            proxy_commands::proxy_get_log_config,
            proxy_commands::proxy_update_log_config,
            proxy_commands::proxy_cleanup_old_logs,
            proxy_commands::proxy_get_database_stats,
            
            // About / App Information
            get_app_version,
            get_database_path,
            get_app_info,
            check_for_updates,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
