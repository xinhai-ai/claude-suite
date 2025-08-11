// proxy/config.rs - 代理配置管理

use crate::proxy::types::*;
use crate::proxy::constants::{DATABASE_NAME, app_dirs::APP_DATA_DIR_NAME};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::fs;
use tokio::sync::{watch, RwLock};
use dirs::home_dir;
use notify::{Watcher, RecursiveMode, recommended_watcher};
use std::sync::mpsc;

/// 本地代理服务配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalProxyConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    #[serde(default)] // 添加默认值支持，向后兼容
    pub skip_local_auth: bool, // 新增：跳过本地token鉴权
}

impl Default for LocalProxyConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: "127.0.0.1".to_string(),
            port: 3128,
            skip_local_auth: false, // 默认不跳过鉴权，确保安全
        }
    }
}

/// 完整的代理配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub local_proxy: LocalProxyConfig,
    pub endpoints: Vec<ProxyEndpoint>,
    pub load_balancing: LoadBalancingConfig,
    pub logging: LoggingConfig,
    pub global_network_proxy: Option<NetworkProxyConfig>,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            local_proxy: LocalProxyConfig::default(),
            endpoints: vec![
                // 默认端点：官方Claude API
                ProxyEndpoint {
                    id: "primary".to_string(),
                    name: "Official Claude API".to_string(),
                    url: "https://api.anthropic.com/v1/messages".to_string(),
                    api_key: String::new(),
                    priority: 1,
                    weight: 100,
                    timeout_ms: 30000,
                    enabled: true,
                    network_proxy: None,
                    auth_config: None,
                }
            ],
            load_balancing: LoadBalancingConfig::default(),
            logging: LoggingConfig::default(),
            global_network_proxy: None,
        }
    }
}

/// 配置热重载管理器
pub struct ConfigManager {
    config: Arc<RwLock<ProxyConfig>>,
    config_sender: watch::Sender<ProxyConfig>,
    _config_receiver: watch::Receiver<ProxyConfig>,
}

impl ConfigManager {
    pub async fn new() -> Result<Self, ProxyError> {
        let initial_config = ProxyConfig::load().await?;
        let (config_sender, config_receiver) = watch::channel(initial_config.clone());
        
        Ok(Self {
            config: Arc::new(RwLock::new(initial_config)),
            config_sender,
            _config_receiver: config_receiver,
        })
    }

    /// 获取当前配置的只读引用
    pub async fn get_config(&self) -> ProxyConfig {
        self.config.read().await.clone()
    }

    /// 更新配置
    pub async fn update_config(&self, new_config: ProxyConfig) -> Result<(), ProxyError> {
        // 验证新配置
        new_config.validate()?;

        // 保存到文件
        new_config.save().await?;

        // 更新内存中的配置
        {
            let mut config = self.config.write().await;
            *config = new_config.clone();
        }

        // 通知所有订阅者
        if let Err(_) = self.config_sender.send(new_config) {
            // 如果发送失败，说明没有活跃的接收者，这是正常的
        }

        Ok(())
    }

    /// 启动文件监控（热重载）
    pub async fn start_file_watcher(&self) -> Result<(), ProxyError> {
        let config_path = ProxyConfig::config_path()?;
        let config_arc = Arc::clone(&self.config);
        let sender = self.config_sender.clone();

        // 创建文件监控器
        tokio::spawn(async move {
            let (tx, rx) = mpsc::channel();
            let mut watcher = match recommended_watcher(tx) {
                Ok(w) => w,
                Err(e) => {
                    println!("Failed to create file watcher: {}", e);
                    return;
                }
            };

            // 监控配置文件
            if let Some(parent_dir) = config_path.parent() {
                if let Err(e) = watcher.watch(parent_dir, RecursiveMode::NonRecursive) {
                    println!("Failed to watch config directory: {}", e);
                    return;
                }
            }

            // 处理文件变更事件
            loop {
                match rx.recv() {
                    Ok(event) => {
                        if let Ok(notify::Event { paths, .. }) = event {
                            if paths.iter().any(|path| path == &config_path) {
                                // 配置文件被修改，重新加载
                                match ProxyConfig::load().await {
                                    Ok(new_config) => {
                                        if let Ok(()) = new_config.validate() {
                                            // 更新内存中的配置
                                            {
                                                let mut config = config_arc.write().await;
                                                *config = new_config.clone();
                                            }

                                            // 通知订阅者
                                            if let Err(_) = sender.send(new_config) {
                                                println!("No active config receivers");
                                            } else {
                                                println!("Configuration reloaded from file");
                                            }
                                        } else {
                                            println!("Invalid configuration detected, ignoring changes");
                                        }
                                    }
                                    Err(e) => {
                                        println!("Failed to reload configuration: {}", e);
                                    }
                                }
                            }
                        }
                    }
                    Err(_) => {
                        // 通道关闭，退出监控循环
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    /// 订阅配置变更
    pub fn subscribe(&self) -> watch::Receiver<ProxyConfig> {
        self.config_sender.subscribe()
    }
}

impl ProxyConfig {
    /// 获取配置文件路径
    pub fn config_path() -> Result<PathBuf, ProxyError> {
        let home = home_dir().ok_or_else(|| {
            ProxyError::InvalidConfiguration("Cannot find home directory".to_string())
        })?;
        
        let claude_dir = home.join(".claude");
        Ok(claude_dir.join("proxy.json"))
    }

    /// 从数据库加载配置
    /// 如果没有提供app_data_dir参数，将使用默认的应用数据目录
    pub async fn load() -> Result<Self, ProxyError> {
        // 使用默认的应用数据目录路径（与Tauri的app_data_dir()保持一致）
        // 在Windows上：%APPDATA%/claude.suite.app
        // 在macOS上：~/Library/Application Support/claude.suite.app  
        // 在Linux上：~/.local/share/claude.suite.app
        let app_data_dir = dirs::data_dir()
            .ok_or_else(|| ProxyError::InvalidConfiguration("Cannot find app data directory".to_string()))?
            .join(APP_DATA_DIR_NAME);
        
        Self::load_from_app_data_dir(&app_data_dir).await
    }

    /// 从指定app_data_dir加载配置
    pub async fn load_from_app_data_dir(app_data_dir: &std::path::Path) -> Result<Self, ProxyError> {
        let db_path = app_data_dir.join(DATABASE_NAME);
        
        // 初始化数据库
        let database = crate::proxy::database::ProxyDatabase::new(Some(&db_path.to_string_lossy())).await?;
        
        // 尝试从数据库加载配置
        let config = database.load_proxy_config().await?;
        
        // 如果数据库中没有配置，检查是否有JSON文件需要迁移
        if config.endpoints.is_empty() {
            if let Ok(json_config) = Self::load_from_json().await {
                println!("🔄 迁移JSON配置到数据库...");
                database.save_proxy_config(&json_config).await?;
                println!("✅ JSON配置已成功迁移到数据库");
                return Ok(json_config);
            }
        }
        
        Ok(config)
    }

    /// 从JSON文件加载配置（用于迁移）
    async fn load_from_json() -> Result<Self, ProxyError> {
        let config_path = Self::config_path()?;
        
        if !config_path.exists() {
            // 如果配置文件不存在，返回默认配置
            return Ok(Self::default());
        }
        
        let content = fs::read_to_string(&config_path)
            .await
            .map_err(|e| ProxyError::InvalidConfiguration(format!("Failed to read config file: {}", e)))?;
            
        let config: Self = serde_json::from_str(&content)
            .map_err(|e| ProxyError::InvalidConfiguration(format!("Failed to parse config: {}", e)))?;
            
        Ok(config)
    }

    /// 保存配置到数据库  
    /// 如果没有提供app_data_dir参数，将使用默认的应用数据目录
    pub async fn save(&self) -> Result<(), ProxyError> {
        // 使用默认的应用数据目录路径（与Tauri的app_data_dir()保持一致）
        let app_data_dir = dirs::data_dir()
            .ok_or_else(|| ProxyError::InvalidConfiguration("Cannot find app data directory".to_string()))?
            .join(APP_DATA_DIR_NAME);
        
        self.save_to_app_data_dir(&app_data_dir).await
    }

    /// 保存配置到指定app_data_dir的数据库
    pub async fn save_to_app_data_dir(&self, app_data_dir: &std::path::Path) -> Result<(), ProxyError> {
        let db_path = app_data_dir.join(DATABASE_NAME);
        
        // 确保目录存在
        fs::create_dir_all(app_data_dir)
            .await
            .map_err(|e| ProxyError::InvalidConfiguration(format!("Failed to create app data directory: {}", e)))?;
        
        // 初始化数据库
        let database = crate::proxy::database::ProxyDatabase::new(Some(&db_path.to_string_lossy())).await?;
        
        // 保存到数据库
        database.save_proxy_config(self).await?;
        
        Ok(())
    }

    // 注意：端点的数据库操作应直接使用 database.rs 中的 ProxyDatabase 方法
    // 参见 commands/proxy.rs 中的实现

    /// 添加端点（保持向后兼容）
    pub fn add_endpoint(&mut self, endpoint: ProxyEndpoint) -> Result<(), ProxyError> {
        // 检查ID是否重复
        if self.endpoints.iter().any(|e| e.id == endpoint.id) {
            return Err(ProxyError::InvalidConfiguration(format!("Endpoint with ID '{}' already exists", endpoint.id)));
        }
        
        self.endpoints.push(endpoint);
        Ok(())
    }


    /// 移除端点（保持向后兼容）
    pub fn remove_endpoint(&mut self, id: &str) -> Result<(), ProxyError> {
        let initial_len = self.endpoints.len();
        self.endpoints.retain(|e| e.id != id);
        
        if self.endpoints.len() == initial_len {
            return Err(ProxyError::InvalidConfiguration(format!("Endpoint with ID '{}' not found", id)));
        }
        
        Ok(())
    }


    /// 更新端点（保持向后兼容）
    pub fn update_endpoint(&mut self, endpoint: ProxyEndpoint) -> Result<(), ProxyError> {
        let pos = self.endpoints.iter()
            .position(|e| e.id == endpoint.id)
            .ok_or_else(|| ProxyError::InvalidConfiguration(format!("Endpoint with ID '{}' not found", endpoint.id)))?;
            
        self.endpoints[pos] = endpoint;
        Ok(())
    }

    /// 获取启用的端点列表，按优先级排序
    pub fn get_enabled_endpoints(&self) -> Vec<&ProxyEndpoint> {
        let mut endpoints: Vec<&ProxyEndpoint> = self.endpoints
            .iter()
            .filter(|e| e.enabled)
            .collect();
            
        // 按优先级排序（数字越小优先级越高）
        endpoints.sort_by_key(|e| e.priority);
        endpoints
    }

    /// 根据负载均衡策略选择端点
    pub fn select_endpoint(&self, request_count: u64) -> Option<&ProxyEndpoint> {
        let enabled_endpoints = self.get_enabled_endpoints();
        
        if enabled_endpoints.is_empty() {
            return None;
        }
        
        match self.load_balancing.strategy {
            LoadBalancingStrategy::Priority => {
                // 优先级模式：总是选择优先级最高的端点
                enabled_endpoints.first().copied()
            }
            LoadBalancingStrategy::RoundRobin => {
                // 轮询模式：根据请求计数循环选择
                let index = (request_count as usize) % enabled_endpoints.len();
                enabled_endpoints.get(index).copied()
            }
            LoadBalancingStrategy::Weighted => {
                // 权重模式：根据权重比例选择
                let total_weight: u32 = enabled_endpoints.iter().map(|e| e.weight).sum();
                if total_weight == 0 {
                    return enabled_endpoints.first().copied();
                }
                
                let mut accumulated_weight = 0;
                let target_weight = (request_count as u32) % total_weight;
                
                for endpoint in &enabled_endpoints {
                    accumulated_weight += endpoint.weight;
                    if target_weight < accumulated_weight {
                        return Some(endpoint);
                    }
                }
                
                enabled_endpoints.first().copied()
            }
        }
    }

    /// 验证配置的有效性
    pub fn validate(&self) -> Result<(), ProxyError> {
        // 检查端口范围
        if self.local_proxy.port < 1024 || self.local_proxy.port > 65535 {
            return Err(ProxyError::InvalidConfiguration("Port must be between 1024 and 65535".to_string()));
        }
        
        // 检查是否有启用的端点
        if !self.endpoints.iter().any(|e| e.enabled) {
            return Err(ProxyError::InvalidConfiguration("At least one endpoint must be enabled".to_string()));
        }
        
        // 检查端点URL格式
        for endpoint in &self.endpoints {
            if endpoint.url.is_empty() {
                return Err(ProxyError::InvalidConfiguration(format!("Endpoint '{}' has empty URL", endpoint.id)));
            }
            
            if !endpoint.url.starts_with("http://") && !endpoint.url.starts_with("https://") {
                return Err(ProxyError::InvalidConfiguration(format!("Endpoint '{}' URL must start with http:// or https://", endpoint.id)));
            }
        }
        
        // 检查网络代理配置
        if let Some(proxy_config) = &self.global_network_proxy {
            if proxy_config.host.is_empty() {
                return Err(ProxyError::InvalidConfiguration("Network proxy host cannot be empty".to_string()));
            }
            
            if proxy_config.port == 0 || proxy_config.port > 65535 {
                return Err(ProxyError::InvalidConfiguration("Network proxy port must be between 1 and 65535".to_string()));
            }
        }
        
        Ok(())
    }

    /// 获取端点by ID
    pub fn get_endpoint(&self, id: &str) -> Option<&ProxyEndpoint> {
        self.endpoints.iter().find(|e| e.id == id)
    }

    /// 获取端点by ID (可变引用)
    pub fn get_endpoint_mut(&mut self, id: &str) -> Option<&mut ProxyEndpoint> {
        self.endpoints.iter_mut().find(|e| e.id == id)
    }

    /// 重新加载配置（用于热重载）
    pub async fn reload(&mut self) -> Result<bool, ProxyError> {
        let new_config = Self::load().await?;
        
        // 检查配置是否发生变化
        let config_changed = serde_json::to_string(self).unwrap_or_default() != 
                           serde_json::to_string(&new_config).unwrap_or_default();
        
        if config_changed {
            *self = new_config;
        }
        
        Ok(config_changed)
    }

    /// 导出配置到指定文件
    pub async fn export_to_file(&self, file_path: &str) -> Result<(), ProxyError> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| ProxyError::InvalidConfiguration(format!("Failed to serialize config for export: {}", e)))?;
        
        fs::write(file_path, content)
            .await
            .map_err(|e| ProxyError::InvalidConfiguration(format!("Failed to export config to {}: {}", file_path, e)))?;
        
        Ok(())
    }

    /// 从指定文件导入配置
    pub async fn import_from_file(file_path: &str) -> Result<Self, ProxyError> {
        let content = fs::read_to_string(file_path)
            .await
            .map_err(|e| ProxyError::InvalidConfiguration(format!("Failed to read config from {}: {}", file_path, e)))?;
        
        let config: Self = serde_json::from_str(&content)
            .map_err(|e| ProxyError::InvalidConfiguration(format!("Failed to parse imported config: {}", e)))?;
        
        // 验证导入的配置
        config.validate()?;
        
        Ok(config)
    }

    /// 获取配置摘要信息
    pub fn get_summary(&self) -> ConfigSummary {
        ConfigSummary {
            local_proxy_enabled: self.local_proxy.enabled,
            local_proxy_port: self.local_proxy.port,
            total_endpoints: self.endpoints.len() as u32,
            enabled_endpoints: self.endpoints.iter().filter(|e| e.enabled).count() as u32,
            load_balancing_strategy: self.load_balancing.strategy.clone(),
            network_proxy_enabled: self.global_network_proxy.is_some(),
            logging_enabled: self.logging.enabled,
        }
    }
}

/// 配置摘要信息
#[derive(Debug, Clone, Serialize)]
pub struct ConfigSummary {
    pub local_proxy_enabled: bool,
    pub local_proxy_port: u16,
    pub total_endpoints: u32,
    pub enabled_endpoints: u32,
    pub load_balancing_strategy: LoadBalancingStrategy,
    pub network_proxy_enabled: bool,
    pub logging_enabled: bool,
}