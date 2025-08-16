// commands/proxy.rs - 代理相关的所有Tauri命令

use crate::proxy::{ProxyManager, ProxyConfig, ProxyEndpoint, 
                   ProxyUsageStats, ProxyLogEntry, ProxyLogFilter, ProxyRealtimeStats, ProxyStatus};
use crate::proxy::types::{PreLogEntry, LogDatabaseConfig, DatabaseStats};
use crate::proxy::database::ProxyDatabase;
use crate::proxy::constants::DATABASE_NAME;
use crate::proxy::client;
use tauri::{command, AppHandle, Manager};
use std::sync::Arc;
use tokio::sync::Mutex;
use serde::{Serialize, Deserialize};
use std::path::PathBuf;
use tokio::fs;


// 全局代理管理器状态
pub type ProxyManagerState = Arc<Mutex<Option<ProxyManager>>>;

// Claude settings.json 备份结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaudeSettingsBackup {
    pub anthropic_base_url: Option<String>,
    pub anthropic_auth_token: Option<String>,
    pub backup_timestamp: chrono::DateTime<chrono::Utc>,
}

// Claude settings 备份状态
pub type ClaudeSettingsBackupState = Arc<Mutex<Option<ClaudeSettingsBackup>>>;

/// 获取 Claude settings.json 文件路径
fn get_claude_settings_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir()
        .ok_or_else(|| "无法找到用户主目录".to_string())?;
    Ok(home.join(".claude").join("settings.json"))
}

/// 读取 Claude settings.json 文件
async fn read_claude_settings() -> Result<serde_json::Value, String> {
    let settings_path = get_claude_settings_path()?;
    if !settings_path.exists() {

        // 如果文件不存在，返回空的 JSON 对象
        return Ok(serde_json::json!({}));
    }
    let content = fs::read_to_string(&settings_path)
        .await
        .map_err(|e| format!("读取 settings.json 失败: {}", e))?;
    serde_json::from_str(&content)
        .map_err(|e| format!("解析 settings.json 失败: {}", e))
}

/// 写入 Claude settings.json 文件
async fn write_claude_settings(settings: &serde_json::Value) -> Result<(), String> {
    let settings_path = get_claude_settings_path()?;
    // 确保目录存在
    if let Some(parent) = settings_path.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("创建目录失败: {}", e))?;
    }
    let content = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("序列化 settings.json 失败: {}", e))?;
    fs::write(&settings_path, content)
        .await
        .map_err(|e| format!("写入 settings.json 失败: {}", e))?;
    

    Ok(())
}

/// 备份当前 Claude settings
async fn backup_claude_settings(app: &AppHandle) -> Result<(), String> {
    let backup_state = app.state::<ClaudeSettingsBackupState>();
    let mut backup_guard = backup_state.lock().await;
    
    let settings = read_claude_settings().await?;
    
    // 从 env 对象中获取设置
    let empty_map = serde_json::Map::new();
    let env_settings = settings.get("env").and_then(|v| v.as_object()).unwrap_or(&empty_map);
    
    let backup = ClaudeSettingsBackup {
        anthropic_base_url: env_settings.get("ANTHROPIC_BASE_URL").and_then(|v| v.as_str()).map(|s| s.to_string()),
        anthropic_auth_token: env_settings.get("ANTHROPIC_AUTH_TOKEN").and_then(|v| v.as_str()).map(|s| s.to_string()),
        backup_timestamp: chrono::Utc::now(),
    };
    
    println!("备份 Claude settings env: ANTHROPIC_BASE_URL={:?}, ANTHROPIC_AUTH_TOKEN={:?}", 
             backup.anthropic_base_url, 
             backup.anthropic_auth_token.as_ref().map(|t| format!("{}***", &t[..8.min(t.len())])));
    
    *backup_guard = Some(backup);
    Ok(())
}

/// 设置代理相关的 Claude settings（使用随机生成的本地token）
async fn set_proxy_claude_settings(config: &ProxyConfig, local_auth_token: &str) -> Result<(), String> {
    let mut settings = read_claude_settings().await?;
    // 确保 env 对象存在
    if !settings.is_object() {
        settings = serde_json::json!({});
    }
    if !settings["env"].is_object() {
        settings["env"] = serde_json::json!({});
    }
    // 设置代理 ANTHROPIC_BASE_URL 到 env 对象中
    let proxy_url = format!("http://{}:{}", config.local_proxy.host, config.local_proxy.port);
    settings["env"]["ANTHROPIC_BASE_URL"] = serde_json::Value::String(proxy_url.clone());
    // 设置随机生成的本地认证token到 env 对象中
    settings["env"]["ANTHROPIC_AUTH_TOKEN"] = serde_json::Value::String(local_auth_token.to_string());
    write_claude_settings(&settings).await?;
    Ok(())
}

/// 恢复原始 Claude settings
async fn restore_claude_settings(app: &AppHandle) -> Result<(), String> {
    let backup_state = app.state::<ClaudeSettingsBackupState>();
    let mut backup_guard = backup_state.lock().await;
    
    if let Some(backup) = backup_guard.take() {
        let mut settings = read_claude_settings().await?;
        
        // 确保 env 对象存在
        if !settings.is_object() {
            settings = serde_json::json!({});
        }
        if !settings["env"].is_object() {
            settings["env"] = serde_json::json!({});
        }
        
        println!("恢复 Claude settings env: ANTHROPIC_BASE_URL={:?}, ANTHROPIC_AUTH_TOKEN={:?}", 
                 backup.anthropic_base_url, 
                 backup.anthropic_auth_token.as_ref().map(|t| format!("{}***", &t[..8.min(t.len())])));
        
        // 恢复 env 中的 ANTHROPIC_BASE_URL
        match backup.anthropic_base_url {
            Some(url) => settings["env"]["ANTHROPIC_BASE_URL"] = serde_json::Value::String(url),
            None => {
                if let Some(env_obj) = settings["env"].as_object_mut() {
                    env_obj.remove("ANTHROPIC_BASE_URL");
                }
            }
        }
        
        // 恢复 env 中的 ANTHROPIC_AUTH_TOKEN
        match backup.anthropic_auth_token {
            Some(token) => settings["env"]["ANTHROPIC_AUTH_TOKEN"] = serde_json::Value::String(token),
            None => {
                if let Some(env_obj) = settings["env"].as_object_mut() {
                    env_obj.remove("ANTHROPIC_AUTH_TOKEN");
                }
            }
        }
        
        write_claude_settings(&settings).await?;

    } else {

    }
    
    Ok(())
}

// 代理服务控制命令
#[command]
pub async fn proxy_start(app: AppHandle) -> Result<ProxyStatus, String> {
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    
    // 加载代理配置
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let config = ProxyConfig::load_from_app_data_dir(&app_data_dir).await.map_err(|e| e.to_string())?;
    
    backup_claude_settings(&app).await?;

    if manager_guard.is_none() {
        let proxy_db_path = app_data_dir.join(DATABASE_NAME);
        *manager_guard = Some(ProxyManager::new_with_db_path_and_app_dir(
            proxy_db_path.to_string_lossy().to_string(),
            app_data_dir.clone()
        ));
    }
    
    let manager = manager_guard.as_mut().unwrap();
    
    let app_clone = app.clone();
    let (status, local_auth_token) = manager.start().await.map_err(|e| {
        // 如果启动失败且备份了设置，恢复 Claude settings
        if !config.local_proxy.skip_local_auth {
            tokio::spawn(async move {
                let _ = restore_claude_settings(&app_clone).await;
            });
        }
        e.to_string()
    })?;
    

    let app_clone2 = app.clone();
    if let Err(e) = set_proxy_claude_settings(&config, &local_auth_token).await {
        let _ = manager.stop().await;
        tokio::spawn(async move {
            let _ = restore_claude_settings(&app_clone2).await;
        });
        return Err(format!("设置Claude settings失败: {}", e));
    }
    
    Ok(status)
}

#[command]
pub async fn proxy_stop(app: AppHandle) -> Result<String, String> {
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    
    // 加载配置以检查是否需要恢复Claude settings
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let config = ProxyConfig::load_from_app_data_dir(&app_data_dir).await.map_err(|e| e.to_string())?;
    
    if let Some(manager) = manager_guard.as_mut() {
        manager.stop().await.map_err(|e| e.to_string())?;
        *manager_guard = None;
    }
    
    // 只有在未跳过本地鉴权时才恢复原始 Claude settings
    if !config.local_proxy.skip_local_auth {
        restore_claude_settings(&app).await?;

    } else {

    }
    
    Ok("代理服务已停止".to_string())
}

#[command]
pub async fn proxy_get_claude_settings_status(app: AppHandle) -> Result<serde_json::Value, String> {
    use serde_json::json;
    
    let backup_state = app.state::<ClaudeSettingsBackupState>();
    let backup_guard = backup_state.lock().await;
    
    // 读取当前 settings
    let current_settings = read_claude_settings().await?;
    let env_settings = current_settings.get("env").and_then(|v| v.as_object());
    
    let current_base_url = env_settings.and_then(|env| env.get("ANTHROPIC_BASE_URL")).and_then(|v| v.as_str());
    let current_auth_token = env_settings.and_then(|env| env.get("ANTHROPIC_AUTH_TOKEN")).and_then(|v| v.as_str());
    
    Ok(json!({
        "current": {
            "ANTHROPIC_BASE_URL": current_base_url,
            "ANTHROPIC_AUTH_TOKEN": current_auth_token.map(|t| format!("{}***", &t[..8.min(t.len())])),
        },
        "backup": backup_guard.as_ref().map(|backup| json!({
            "ANTHROPIC_BASE_URL": backup.anthropic_base_url,
            "ANTHROPIC_AUTH_TOKEN": backup.anthropic_auth_token.as_ref().map(|t| format!("{}***", &t[..8.min(t.len())])),
            "backup_timestamp": backup.backup_timestamp,
        })),
        "has_backup": backup_guard.is_some(),
    }))
}

#[command]
pub async fn proxy_test_claude_settings() -> Result<String, String> {
    // 测试读取和写入 Claude settings.json
    let settings_path = get_claude_settings_path()?;
    
    // 检查文件是否存在
    let file_exists = settings_path.exists();


    
    // 读取当前设置
    let current_settings = read_claude_settings().await?;

    
    // 检查 env 字段
    if let Some(env) = current_settings.get("env") {

        
        if let Some(base_url) = env.get("ANTHROPIC_BASE_URL") {

        } else {

        }
        
        if let Some(auth_token) = env.get("ANTHROPIC_AUTH_TOKEN") {
            let token_str = auth_token.as_str().unwrap_or("");
            if token_str.len() > 12 {

            } else {

            }
        } else {

        }
    } else {

    }
    
    Ok(format!("Claude settings 文件路径: {:?}, 存在: {}", settings_path, file_exists))
}

#[command]
pub async fn proxy_get_status(app: AppHandle) -> Result<Option<ProxyStatus>, String> {
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let manager_guard = proxy_manager_state.lock().await;
    
    Ok(manager_guard.as_ref().map(|m| m.get_status()))
}

#[command]
pub async fn proxy_reload_config(app: AppHandle) -> Result<String, String> {
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    
    if let Some(manager) = manager_guard.as_mut() {
        manager.reload_config().await.map_err(|e| e.to_string())?;
    }
    
    Ok("代理配置已重新加载".to_string())
}

// 代理配置管理命令
#[command]
pub async fn proxy_get_config(app: AppHandle) -> Result<ProxyConfig, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    ProxyConfig::load_from_app_data_dir(&app_data_dir).await.map_err(|e| e.to_string())
}

#[command]
pub async fn proxy_save_config(app: AppHandle, config: ProxyConfig) -> Result<String, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    config.save_to_app_data_dir(&app_data_dir).await.map_err(|e| e.to_string())?;
    Ok("代理配置已保存".to_string())
}

#[command]
pub async fn proxy_add_endpoint(app: AppHandle, endpoint: ProxyEndpoint) -> Result<String, String> {
    // 使用app_data_dir获取数据库路径
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let db_path = app_data_dir.join(DATABASE_NAME);

    // 初始化数据库
    let database = ProxyDatabase::new(Some(&db_path.to_string_lossy())).await
        .map_err(|e| format!("数据库初始化失败: {}", e))?;
    
    // 直接添加到数据库
    database.add_endpoint(&endpoint).await
        .map_err(|e| format!("添加端点失败: {}", e))?;
    
    // 如果代理服务正在运行，立即重新加载配置
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    if let Some(manager) = manager_guard.as_mut() {
        if let Err(e) = manager.reload_config().await {
            println!("⚠️  Warning: Failed to reload proxy config after adding endpoint: {}", e);
        } else {
            println!("✅ Proxy config reloaded after adding endpoint: {}", endpoint.name);
        }
    }
    
    Ok("端点已添加并刷新配置".to_string())
}

#[command]
pub async fn proxy_remove_endpoint(app: AppHandle, id: String) -> Result<String, String> {
    // 使用app_data_dir获取数据库路径
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let db_path = app_data_dir.join(DATABASE_NAME);
    
    // 初始化数据库
    let database = ProxyDatabase::new(Some(&db_path.to_string_lossy())).await
        .map_err(|e| format!("数据库初始化失败: {}", e))?;
    
    // 直接从数据库删除
    database.remove_endpoint(&id).await
        .map_err(|e| format!("删除端点失败: {}", e))?;
    
    // 如果代理服务正在运行，立即重新加载配置
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    if let Some(manager) = manager_guard.as_mut() {
        if let Err(e) = manager.reload_config().await {
            println!("⚠️  Warning: Failed to reload proxy config after removing endpoint: {}", e);
        } else {
            println!("✅ Proxy config reloaded after removing endpoint: {}", id);
        }
    }
    
    Ok("端点已删除并刷新配置".to_string())
}

#[command]
pub async fn proxy_update_endpoint(app: AppHandle, endpoint: ProxyEndpoint) -> Result<String, String> {
    // 使用app_data_dir获取数据库路径
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let db_path = app_data_dir.join(DATABASE_NAME);
    
    // 初始化数据库
    let database = ProxyDatabase::new(Some(&db_path.to_string_lossy())).await
        .map_err(|e| format!("数据库初始化失败: {}", e))?;
    
    // 直接在数据库中更新
    database.update_endpoint(&endpoint).await
        .map_err(|e| format!("更新端点失败: {}", e))?;
    
    // 如果代理服务正在运行，立即重新加载配置
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    if let Some(manager) = manager_guard.as_mut() {
        if let Err(e) = manager.reload_config().await {
            println!("⚠️  Warning: Failed to reload proxy config after updating endpoint: {}", e);
        } else {
            println!("✅ Proxy config reloaded after updating endpoint: {}", endpoint.name);
        }
    }
    
    Ok("端点已更新并刷新配置".to_string())
}

#[command]
pub async fn proxy_test_endpoint(endpoint: ProxyEndpoint) -> Result<String, String> {
    let (message, _response_time) = client::test_endpoint_connection(endpoint, None)
        .await
        .map_err(|e| e.to_string())?;
    Ok(message)
}

#[command]
pub async fn proxy_import_relay_station(
    app: AppHandle,
    station_id: String,
    token_id: String,
    endpoint_config: serde_json::Value,
) -> Result<ProxyEndpoint, String> {
    use crate::proxy::types::{ProxyAuthConfig, AuthType};
    use crate::commands::relay_stations::{get_relay_station, list_station_tokens, RelayStationAdapter};
    use uuid::Uuid;
    
    // 获取中转站信息
    let station = get_relay_station(station_id.clone(), app.clone()).await
        .map_err(|e| format!("获取中转站失败: {}", e))?
        .ok_or_else(|| "中转站不存在".to_string())?;
    
    let (token_value, token_name) = match station.adapter {
        RelayStationAdapter::Custom => {
            // 对于自定义中转站，直接使用系统token
            (station.system_token.clone(), "系统Token".to_string())
        },
        _ => {
            // 对于其他类型的中转站，获取指定的token
            let tokens_response = list_station_tokens(station_id.clone(), None, None, app).await
                .map_err(|e| format!("获取Token列表失败: {}", e))?;
            
            let token = tokens_response.items
                .into_iter()
                .find(|t| t.id == token_id)
                .ok_or_else(|| "Token不存在".to_string())?;
            
            (token.token, token.name)
        }
    };

    // 解析端点配置
    let name = endpoint_config.get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&format!("{}-{}", station.name, token_name))
        .to_string();
    
    let priority = endpoint_config.get("priority")
        .and_then(|v| v.as_u64())
        .unwrap_or(10) as u32;
    
    let weight = endpoint_config.get("weight")
        .and_then(|v| v.as_u64())
        .unwrap_or(100) as u32;
    
    let enabled = endpoint_config.get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    
    // 创建认证配置
    let auth_config = ProxyAuthConfig {
        auth_type: match station.auth_method {
            crate::commands::relay_stations::AuthMethod::BearerToken => AuthType::BearerToken,
            crate::commands::relay_stations::AuthMethod::ApiKey => AuthType::ApiKey,
            crate::commands::relay_stations::AuthMethod::Custom => AuthType::CustomHeader,
        },
        header_name: Some("x-api-key".to_string()), // 默认使用x-api-key
        token: token_value,
        relay_station_id: Some(station.id.clone()),
        relay_station_token_id: if matches!(station.adapter, RelayStationAdapter::Custom) { 
            None 
        } else { 
            Some(token_id) 
        },
        is_custom_relay_token: matches!(station.adapter, RelayStationAdapter::Custom),
    };
    
    // 创建代理端点
    let endpoint = ProxyEndpoint {
        id: Uuid::new_v4().to_string(),
        name,
        url: station.api_url,
        api_key: String::new(), // 使用auth_config代替，保持向后兼容
        priority,
        weight,
        timeout_ms: 30000, // 默认30秒超时
        enabled,
        network_proxy: None, // 默认不使用网络代理
        auth_config: Some(auth_config),
    };

    Ok(endpoint)
}

// 代理统计查询命令
#[command]
pub async fn proxy_get_usage_stats(app: AppHandle, time_range: Option<String>) -> Result<ProxyUsageStats, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.get_usage_stats(time_range).await.map_err(|e| e.to_string())
}

#[command]
pub async fn proxy_get_logs(
    app: AppHandle,
    limit: Option<u32>,
    offset: Option<u32>,
    filter: Option<ProxyLogFilter>,
) -> Result<Vec<ProxyLogEntry>, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);
        
    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.get_logs(limit.unwrap_or(100), offset.unwrap_or(0), filter)
        .await
        .map_err(|e| e.to_string())
}

#[command]
pub async fn proxy_get_realtime_stats(app: AppHandle) -> Result<Option<ProxyRealtimeStats>, String> {
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let manager_guard = proxy_manager_state.lock().await;
    
    if let Some(manager) = manager_guard.as_ref() {
        Ok(Some(manager.get_realtime_stats().await))
    } else {
        Ok(None)
    }
}

#[command]
pub async fn proxy_export_logs(
    app: AppHandle,
    format: String,
    time_range: String,
    file_path: String,
) -> Result<String, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.export_logs(format, time_range, file_path)
        .await
        .map_err(|e| e.to_string())
}

#[command]
pub async fn proxy_get_logs_count(
    app: AppHandle,
    filter: Option<ProxyLogFilter>
) -> Result<u64, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.get_logs_count(filter)
        .await
        .map_err(|e| e.to_string())
}

#[command]
pub async fn proxy_get_available_models(app: AppHandle) -> Result<Vec<String>, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.get_available_models()
        .await
        .map_err(|e| e.to_string())
}

/// 获取所有预日志（活动的请求）
#[command]
pub async fn proxy_get_pre_logs(app: AppHandle) -> Result<Vec<PreLogEntry>, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.get_pre_logs()
        .map_err(|e| e.to_string())
}

/// 获取指定请求ID的预日志
#[command] 
pub async fn proxy_get_pre_log_by_id(app: AppHandle, request_id: String) -> Result<Option<PreLogEntry>, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.get_pre_log_by_id(&request_id)
        .map_err(|e| e.to_string())
}

/// 获取所有预日志条目（用于实时显示请求状态）
#[command]
pub async fn proxy_get_all_pre_logs(app: AppHandle) -> Result<Vec<PreLogEntry>, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.get_pre_logs()
        .map_err(|e| e.to_string())
}

/// 清理指定时间之前的预日志（防止数据库过大）
#[command]
pub async fn proxy_cleanup_old_pre_logs(app: AppHandle, hours_ago: u32) -> Result<u64, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await.map_err(|e| e.to_string())?;
    database.cleanup_old_pre_logs(hours_ago)
        .map_err(|e| e.to_string())
}

/// 获取日志配置
#[command]
pub async fn proxy_get_log_config(app: AppHandle) -> Result<LogDatabaseConfig, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await
        .map_err(|e| e.to_string())?;
    
    database.get_log_config_public().await
        .map_err(|e| e.to_string())
}

/// 更新日志配置
#[command]
pub async fn proxy_update_log_config(app: AppHandle, config: LogDatabaseConfig) -> Result<String, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await
        .map_err(|e| e.to_string())?;
    
    database.update_log_config(&config).await
        .map_err(|e| e.to_string())?;
    
    Ok("日志配置已更新".to_string())
}

/// 手动清理指定天数之前的旧日志
#[command]
pub async fn proxy_cleanup_old_logs(app: AppHandle, days_to_keep: u32) -> Result<u64, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await
        .map_err(|e| e.to_string())?;
    
    database.cleanup_old_logs(days_to_keep).await
        .map_err(|e| e.to_string())
}

/// 获取数据库统计信息
#[command]
pub async fn proxy_get_database_stats(app: AppHandle) -> Result<DatabaseStats, String> {
    let proxy_db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join(DATABASE_NAME);

    let database = ProxyDatabase::new(Some(&proxy_db_path.to_string_lossy())).await
        .map_err(|e| e.to_string())?;
    
    database.get_database_stats().await
        .map_err(|e| e.to_string())
}

// 初始化 Claude settings 备份状态
pub fn init_claude_settings_backup_state() -> ClaudeSettingsBackupState {
    Arc::new(Mutex::new(None))
}