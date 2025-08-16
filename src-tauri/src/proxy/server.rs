// proxy/server.rs - HTTP代理服务器

use crate::proxy::{config::ProxyConfig, stats_collector::ProxyStatsCollector, types::*};
use axum::{
    extract::{Request, State},
    response::Response,
    routing::any,
    Router,
};
use hyper::StatusCode;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{Mutex, oneshot};
use tower_http::cors::CorsLayer;

/// HTTP代理服务器
pub struct ProxyServer {
    config: ProxyConfig,
    stats_collector: ProxyStatsCollector,
    is_running: Arc<Mutex<bool>>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    db_path: Option<String>, // 新增：数据库路径
    app_data_dir: Option<std::path::PathBuf>, // 新增：应用数据目录路径
    local_auth_token: Option<String>, // 新增：本地生成的认证token
    server_state: Option<ProxyServerState>, // 新增：保存服务器状态的引用
}

/// 代理服务器状态，包含共享数据
#[derive(Clone)]
pub struct ProxyServerState {
    pub config: Arc<Mutex<ProxyConfig>>,
    pub stats_collector: ProxyStatsCollector,
    pub endpoint_manager: Arc<crate::proxy::endpoint_manager::EndpointManager>,
    pub request_handler: Arc<crate::proxy::request_handler::RequestHandler>,
    pub local_auth_token: Option<String>, // 新增：本地生成的认证token
}

impl ProxyServer {
    /// 创建新的代理服务器实例
    pub async fn new(config: ProxyConfig, stats_collector: ProxyStatsCollector) -> Result<Self, ProxyError> {
        // 验证配置
        config.validate()?;
        
        Ok(Self {
            config,
            stats_collector,
            is_running: Arc::new(Mutex::new(false)),
            shutdown_tx: None,
            db_path: None,
            app_data_dir: None,
            local_auth_token: None,
            server_state: None,
        })
    }
    
    /// 创建新的代理服务器实例（带数据库路径和应用数据目录）
    pub async fn new_with_db_path_and_app_dir(
        config: ProxyConfig, 
        stats_collector: ProxyStatsCollector,
        db_path: String,
        app_data_dir: Option<std::path::PathBuf>
    ) -> Result<Self, ProxyError> {
        // 验证配置
        config.validate()?;
        
        Ok(Self {
            config,
            stats_collector,
            is_running: Arc::new(Mutex::new(false)),
            shutdown_tx: None,
            db_path: Some(db_path),
            app_data_dir,
            local_auth_token: None,
            server_state: None,
        })
    }
    
    /// 创建新的代理服务器实例（带数据库路径）
    pub async fn new_with_db_path(
        config: ProxyConfig, 
        stats_collector: ProxyStatsCollector,
        db_path: String
    ) -> Result<Self, ProxyError> {
        Self::new_with_db_path_and_app_dir(config, stats_collector, db_path, None).await
    }

    /// 启动代理服务器
    pub async fn start(&mut self) -> Result<(), ProxyError> {
        let mut running = self.is_running.lock().await;
        if *running {
            return Err(ProxyError::AlreadyRunning);
        }

        // 生成随机的本地认证token
        let local_token = crate::proxy::utils::generate_random_api_token();

        
        // 如果有应用数据目录，写入token文件
        if let Some(app_data_dir) = &self.app_data_dir {
            if let Err(e) = crate::proxy::utils::write_local_auth_token(app_data_dir, &local_token) {
                eprintln!("⚠️  Failed to write local auth token file: {}", e);
            }
        }
        
        // 存储token供后续使用
        self.local_auth_token = Some(local_token.clone());

        let addr = SocketAddr::from(([127, 0, 0, 1], self.config.local_proxy.port));
        
        // 创建共享配置引用，让 request_handler 和 server_state 使用同一个配置
        let shared_config = Arc::new(Mutex::new(self.config.clone()));
        
        // 创建共享状态
        let request_handler = if let Some(db_path) = &self.db_path {
            // 使用指定的数据库路径和应用数据目录
            Arc::new(crate::proxy::request_handler::RequestHandler::new_with_db_path(
                shared_config.clone(), // 使用共享配置
                self.stats_collector.clone(),
                db_path
            ).await?)
        } else {
            // 使用默认路径
            Arc::new(crate::proxy::request_handler::RequestHandler::new(
                shared_config.clone(), // 使用共享配置
                self.stats_collector.clone(),
            ).await?)
        };
        
        let state = ProxyServerState {
            config: shared_config, // 使用同一个共享配置
            stats_collector: self.stats_collector.clone(),
            endpoint_manager: Arc::new(crate::proxy::endpoint_manager::EndpointManager::new()),
            request_handler,
            local_auth_token: self.local_auth_token.clone(),
        };
        
        // 保存状态引用
        self.server_state = Some(state.clone());

        // 创建路由
        let app = Router::new()
            .route("/v1/messages", any(handle_claude_messages))
            .route("/health", any(handle_health_check))
            .layer(CorsLayer::permissive())
            .with_state(state);

        // 创建shutdown channel
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        self.shutdown_tx = Some(shutdown_tx);

        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .map_err(|e| ProxyError::NetworkError(format!("Failed to bind to {}: {}", addr, e)))?;
        *running = true;

        // 启动服务器
        let server_task = async move {
            axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = shutdown_rx.await;
                })
                .await
                .map_err(|e| ProxyError::NetworkError(format!("Server error: {}", e)))
        };

        // 在后台运行服务器
        tokio::spawn(server_task);
        
        Ok(())
    }

    /// 停止代理服务器
    pub async fn stop(&mut self) -> Result<(), ProxyError> {
        let mut running = self.is_running.lock().await;
        if !*running {
            return Err(ProxyError::NotRunning);
        }

        if let Some(shutdown_tx) = self.shutdown_tx.take() {
            let _ = shutdown_tx.send(());
        }

        // 清理token文件（如果有app_data_dir）
        if let Some(app_data_dir) = &self.app_data_dir {
            let token_file_path = app_data_dir.join("local_proxy_token.txt");
            if token_file_path.exists() {
                if let Err(e) = std::fs::remove_file(&token_file_path) {
                    eprintln!("⚠️  Failed to cleanup token file: {}", e);
                }
            }
        }

        // 清理内存中的token
        self.local_auth_token = None;


        *running = false;
        Ok(())
    }

    /// 获取本地生成的认证token
    pub fn get_local_auth_token(&self) -> Option<String> {
        self.local_auth_token.clone()
    }

    /// 检查服务器是否在运行
    pub async fn is_running(&self) -> bool {
        *self.is_running.lock().await
    }

    /// 获取服务器配置
    pub fn config(&self) -> &ProxyConfig {
        &self.config
    }

    /// 获取统计收集器
    pub fn stats_collector(&self) -> &ProxyStatsCollector {
        &self.stats_collector
    }

    /// 更新配置
    pub async fn update_config(&mut self, new_config: ProxyConfig) -> Result<(), ProxyError> {
        new_config.validate()?;
        
        // 更新内部配置
        self.config = new_config.clone();
        
        // 如果服务器正在运行，同时更新共享状态中的配置
        if let Some(ref server_state) = self.server_state {
            let mut config_guard = server_state.config.lock().await;
            *config_guard = new_config.clone();
            println!("✅ Updated shared server config with {} endpoints", new_config.endpoints.len());
        }
        
        Ok(())
    }
}

/// 处理Claude API消息请求
async fn handle_claude_messages(
    State(state): State<ProxyServerState>,
    mut request: Request,
) -> Result<Response, (StatusCode, String)> {
    // 先获取配置
    let config = state.config.lock().await;
    let skip_local_auth = config.local_proxy.skip_local_auth;
    
    // 验证和处理本地认证token（除非配置跳过）
    if !skip_local_auth {
        if let Some(local_token) = &state.local_auth_token {
            // 检查请求的Authorization header
            if let Some(auth_header) = request.headers().get("authorization") {
                if let Ok(auth_str) = auth_header.to_str() {
                    // 检查是否匹配本地生成的token
                    let expected_auth = format!("Bearer {}", local_token);
                    if auth_str != expected_auth {
                        return Err((StatusCode::UNAUTHORIZED, "Invalid local auth token".to_string()));
                    }
                }
            } else {

                return Err((StatusCode::UNAUTHORIZED, "No Authorization header provided".to_string()));
            }
        }
    }
    // 覆写Authorization header为真实的端点认证
    if let Some(first_endpoint) = config.endpoints.iter().find(|e| e.enabled) {
        let headers = request.headers_mut();
        
        // 根据端点认证配置设置正确的Authorization header
        if let Some(auth_config) = &first_endpoint.auth_config {
            match auth_config.auth_type {
                crate::proxy::types::AuthType::BearerToken => {
                    // 自动添加sk-前缀处理（自定义中转站token除外）
                    let token_with_prefix = if auth_config.is_custom_relay_token {
                        // 自定义中转站的token不添加前缀
                        auth_config.token.clone()
                    } else if auth_config.token.starts_with("sk-") {
                        auth_config.token.clone()
                    } else {
                        format!("sk-{}", auth_config.token)
                    };
                    let real_auth = format!("Bearer {}", token_with_prefix);
                    if let Ok(header_value) = hyper::header::HeaderValue::from_str(&real_auth) {
                        headers.insert("authorization", header_value);

                    }
                },
                crate::proxy::types::AuthType::ApiKey => {
                    let header_name = auth_config.header_name.as_deref().unwrap_or("x-api-key");
                    if header_name.to_lowercase() == "authorization" {
                        // 自动添加sk-前缀处理（自定义中转站token除外）
                        let token_with_prefix = if auth_config.is_custom_relay_token {
                            // 自定义中转站的token不添加前缀
                            auth_config.token.clone()
                        } else if auth_config.token.starts_with("sk-") {
                            auth_config.token.clone()
                        } else {
                            format!("sk-{}", auth_config.token)
                        };
                        let real_auth = format!("Bearer {}", token_with_prefix);
                        if let Ok(header_value) = hyper::header::HeaderValue::from_str(&real_auth) {
                            headers.insert("authorization", header_value);

                        }
                    }
                },
                crate::proxy::types::AuthType::CustomHeader => {
                    if let Some(header_name) = &auth_config.header_name {
                        if header_name.to_lowercase() == "authorization" {
                            // 自动添加sk-前缀处理（自定义中转站token除外）
                            let token_with_prefix = if auth_config.is_custom_relay_token {
                                // 自定义中转站的token不添加前缀
                                auth_config.token.clone()
                            } else if auth_config.token.starts_with("sk-") {
                                auth_config.token.clone()
                            } else {
                                format!("sk-{}", auth_config.token)
                            };
                            let real_auth = format!("Bearer {}", token_with_prefix);
                            if let Ok(header_value) = hyper::header::HeaderValue::from_str(&real_auth) {
                                headers.insert("authorization", header_value);

                            }
                        }
                    }
                }
            }
        } else if !first_endpoint.api_key.is_empty() {
            // 向后兼容：使用api_key字段，同样添加sk-前缀
            let token_with_prefix = if first_endpoint.api_key.starts_with("sk-") {
                first_endpoint.api_key.clone()
            } else {
                format!("sk-{}", first_endpoint.api_key)
            };
            let real_auth = format!("Bearer {}", token_with_prefix);
            if let Ok(header_value) = hyper::header::HeaderValue::from_str(&real_auth) {
                headers.insert("authorization", header_value);

            }
        }
    } else {

    }
    
    // 释放config锁
    drop(config);

    // 处理请求
    state.request_handler
        .handle_request(request)
        .await
        .map_err(|e| {
            eprintln!("Request handling error: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Request handling error: {}", e))
        })
}

/// 处理健康检查请求
async fn handle_health_check(
    State(_state): State<ProxyServerState>,
) -> Result<String, (StatusCode, String)> {
    Ok("OK".to_string())
}