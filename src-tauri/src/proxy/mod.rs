// proxy/mod.rs - 代理服务模块入口

pub mod constants;
pub mod types;
pub mod config;
pub mod server;
pub mod client;
pub mod endpoint_manager;
pub mod request_handler;
pub mod json_to_streaming_response;
pub mod streaming_response_body;
pub mod stats_collector;
pub mod logger;
pub mod database;
pub mod utils;

// 对外暴露的核心接口
pub use types::*;
pub use config::ProxyConfig;
pub use server::ProxyServer;
pub use stats_collector::{ProxyStatsCollector, ProxyRealtimeStats};

/// 代理服务管理器（单例）
pub struct ProxyManager {
    server: Option<ProxyServer>,
    stats_collector: ProxyStatsCollector,
    config: ProxyConfig,
    db_path: Option<String>, // 新增：数据库路径
    app_data_dir: Option<std::path::PathBuf>, // 新增：应用数据目录路径
}

impl ProxyManager {
    /// 创建新的代理管理器实例
    pub fn new() -> Self {
        let config = ProxyConfig::default();
        let stats_collector = ProxyStatsCollector::new();
        
        Self {
            server: None,
            stats_collector,
            config,
            db_path: None,
            app_data_dir: None,
        }
    }
    
    /// 创建新的代理管理器实例（带数据库路径和应用数据目录）
    pub fn new_with_db_path_and_app_dir(db_path: String, app_data_dir: std::path::PathBuf) -> Self {
        let config = ProxyConfig::default();
        let stats_collector = ProxyStatsCollector::new();
        
        Self {
            server: None,
            stats_collector,
            config,
            db_path: Some(db_path),
            app_data_dir: Some(app_data_dir),
        }
    }

    /// 创建新的代理管理器实例（带数据库路径）
    pub fn new_with_db_path(db_path: String) -> Self {
        Self::new_with_db_path_and_app_dir(db_path, std::env::temp_dir())
    }

    /// 启动代理服务
    pub async fn start(&mut self) -> Result<(ProxyStatus, String), ProxyError> {
        if self.server.is_some() {
            return Err(ProxyError::AlreadyRunning);
        }

        // 加载最新配置
        let config_result = if let Some(app_data_dir) = &self.app_data_dir {
            ProxyConfig::load_from_app_data_dir(app_data_dir).await
        } else {
            ProxyConfig::load().await
        };
        
        match config_result {
            Ok(config) => {
                println!("✅ Loaded proxy config - skip_local_auth: {}", config.local_proxy.skip_local_auth);
                self.config = config;
            }
            Err(e) => {
                eprintln!("Failed to load proxy config, using default: {}", e);
                // 使用默认配置并保存
                self.config = ProxyConfig::default();
                println!("ℹ️  Using default config - skip_local_auth: {}", self.config.local_proxy.skip_local_auth);
                let save_result = if let Some(app_data_dir) = &self.app_data_dir {
                    self.config.save_to_app_data_dir(app_data_dir).await
                } else {
                    self.config.save().await
                };
                if let Err(save_err) = save_result {
                    eprintln!("Failed to save default config: {}", save_err);
                }
            }
        }

        // 创建并启动服务器
        let mut server = if let Some(db_path) = &self.db_path {
            ProxyServer::new_with_db_path_and_app_dir(
                self.config.clone(), 
                self.stats_collector.clone(), 
                db_path.clone(),
                self.app_data_dir.clone()
            ).await?
        } else {
            ProxyServer::new(self.config.clone(), self.stats_collector.clone()).await?
        };
        
        server.start().await?;
        
        // 获取服务器生成的本地认证token
        let local_auth_token = server.get_local_auth_token()
            .ok_or_else(|| ProxyError::InternalError("Failed to get local auth token".to_string()))?;

        // 重置统计数据
        self.stats_collector.reset().await;

        self.server = Some(server);

        Ok((self.get_status(), local_auth_token))
    }

    /// 停止代理服务
    pub async fn stop(&mut self) -> Result<(), ProxyError> {
        if let Some(mut server) = self.server.take() {
            server.stop().await?;
        }
        Ok(())
    }

    /// 获取代理状态
    pub fn get_status(&self) -> ProxyStatus {
        ProxyStatus {
            is_running: self.server.is_some(),
            host: self.config.local_proxy.host.clone(),
            port: self.config.local_proxy.port,
            uptime_seconds: self.stats_collector.get_uptime().map(|d| d.as_secs()),
            active_endpoints: self.config.endpoints.iter()
                .filter(|e| e.enabled)
                .map(|e| e.id.clone())
                .collect(),
            total_requests: self.stats_collector.get_total_requests(),
        }
    }

    /// 重新加载配置
    pub async fn reload_config(&mut self) -> Result<(), ProxyError> {
        // 从正确的位置重新加载配置
        let new_config = if let Some(app_data_dir) = &self.app_data_dir {
            ProxyConfig::load_from_app_data_dir(app_data_dir).await?
        } else {
            ProxyConfig::load().await?
        };
        
        // 检查配置是否实际发生了变化
        let config_changed = serde_json::to_string(&self.config).unwrap_or_default() != 
                           serde_json::to_string(&new_config).unwrap_or_default();
        
        if !config_changed {
            println!("📌 Proxy config unchanged, skipping reload");
            return Ok(());
        }
        
        println!("🔄 Reloading proxy config with {} endpoints", new_config.endpoints.len());
        self.config = new_config;

        // 如果服务正在运行，需要重启以应用新配置
        if let Some(ref mut server) = self.server {
            // 尝试热更新配置而不重启服务器
            if let Err(e) = server.update_config(self.config.clone()).await {
                println!("⚠️  Hot config update failed, restarting proxy server: {}", e);
                // 如果热更新失败，则重启服务器
                self.stop().await?;
                let _ = self.start().await?; // 忽略返回的token，因为这里只是重新加载配置
            } else {
                println!("✅ Proxy config hot-reloaded successfully");
            }
        }

        Ok(())
    }

    /// 获取实时统计数据
    pub async fn get_realtime_stats(&self) -> ProxyRealtimeStats {
        self.stats_collector.get_realtime_stats().await
    }
}

impl Default for ProxyManager {
    fn default() -> Self {
        Self::new()
    }
}