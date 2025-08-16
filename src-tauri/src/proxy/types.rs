// proxy/types.rs - 代理服务相关的数据结构定义

use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// 代理服务状态
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProxyStatus {
    pub is_running: bool,
    pub host: String,
    pub port: u16,
    pub uptime_seconds: Option<u64>,
    pub active_endpoints: Vec<String>,
    pub total_requests: u64,
}

/// 代理错误类型
#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error("Proxy service is already running")]
    AlreadyRunning,
    
    #[error("Proxy service is not running")]
    NotRunning,
    
    #[error("Configuration error: {0}")]
    InvalidConfiguration(String),
    
    #[error("Network error: {0}")]
    NetworkError(String),
    
    #[error("Database error: {0}")]
    DatabaseError(String),
    
    #[error("Internal error: {0}")]
    InternalError(String),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    
    #[error("HTTP error: {0}")]
    Http(String),
    
    #[error("HTTP {0} error: {1}")]
    HttpError(u16, String),
    
    #[error("Endpoint error: {0}")]
    Endpoint(String),
    
    #[error("Binary data detected in streaming response")]
    BinaryDataDetected,
}

/// 网络代理类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkProxyType {
    Http,
    Https,
    Socks5,
}

/// 网络代理配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkProxyConfig {
    pub proxy_type: NetworkProxyType,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub use_tls: bool,
}

/// 网络代理类型（旧版本，保留兼容性）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProxyType {
    Http {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
    },
    Socks5 {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
    },
    Direct, // 直连，不使用代理
}

/// 网络代理配置（旧版本，保留兼容性）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkProxy {
    pub enabled: bool,
    pub proxy_type: ProxyType,
}

/// Claude API 端点配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyEndpoint {
    pub id: String,
    pub name: String,
    pub url: String,
    pub api_key: String, // 保持向后兼容
    pub priority: u32,
    pub weight: u32,
    pub timeout_ms: u64,
    pub enabled: bool,
    pub network_proxy: Option<NetworkProxyConfig>,
    pub auth_config: Option<ProxyAuthConfig>,
}

/// 代理认证配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyAuthConfig {
    pub auth_type: AuthType,
    pub header_name: Option<String>, // 自定义header名称
    pub token: String,
    // 关联的中转站信息
    pub relay_station_id: Option<String>,
    pub relay_station_token_id: Option<String>,
    // 标识是否来自自定义中转站（不需要添加sk-前缀）
    #[serde(default)]
    pub is_custom_relay_token: bool,
}

/// 认证类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuthType {
    #[serde(rename = "api_key")]
    ApiKey,
    #[serde(rename = "bearer_token")]
    BearerToken,
    #[serde(rename = "custom_header")]
    CustomHeader,
}

/// 端点健康状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EndpointHealth {
    Healthy,
    Degraded { consecutive_failures: u32 },
    Unhealthy { last_failure: DateTime<Utc> },
}

/// 端点健康状态字符串表示
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointHealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

impl From<&EndpointHealth> for EndpointHealthStatus {
    fn from(health: &EndpointHealth) -> Self {
        match health {
            EndpointHealth::Healthy => EndpointHealthStatus::Healthy,
            EndpointHealth::Degraded { .. } => EndpointHealthStatus::Degraded,
            EndpointHealth::Unhealthy { .. } => EndpointHealthStatus::Unhealthy,
        }
    }
}

/// 负载均衡策略
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadBalancingStrategy {
    Priority,    // 优先级模式
    RoundRobin, // 轮询模式
    Weighted,   // 权重模式
}

/// 负载均衡配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadBalancingConfig {
    pub strategy: LoadBalancingStrategy,
    pub retry_attempts: u32,
}

/// 日志级别
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// 日志配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub enabled: bool,
    pub level: LogLevel,
    pub max_file_size_mb: u32,
    pub retention_days: u32,
}

/// 请求处理状态
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum RequestStatus {
    /// 已接收请求，等待处理
    Received,
    /// 正在尝试连接端点
    Connecting { endpoint_name: String, attempt: u32 },
    /// 正在等待端点响应
    WaitingResponse { endpoint_name: String, attempt: u32 },
    /// 流式传输中（SSE）
    Streaming { endpoint_name: String, bytes_sent: u64, estimated_total: Option<u64> },
    /// 流式传输完成，等待连接断开
    StreamingCompleted { endpoint_name: String, total_bytes: u64, duration_ms: u64 },
    /// 请求成功完成
    Completed,
    /// 请求失败
    Failed { error: String },
}

/// 预日志条目（请求开始时立即创建）
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PreLogEntry {
    pub request_id: String,
    pub timestamp: DateTime<Utc>,
    pub client_ip: String,
    pub method: String,
    pub path: String,
    pub is_stream: bool,
    pub client_request_headers: Option<String>, // 客户端请求headers（JSON格式）
    pub client_request_body: Option<String>,    // 客户端请求体
    pub model: Option<String>,                  // 从请求中提取的模型
    pub status: RequestStatus,
    pub debug_mode: bool,
    /// 状态更新历史
    pub status_updates: Vec<RequestStatusUpdate>,
}

/// 请求状态更新记录
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RequestStatusUpdate {
    pub timestamp: DateTime<Utc>,
    pub status: RequestStatus,
    pub details: Option<String>,
}

/// 代理日志条目
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProxyLogEntry {
    pub timestamp: DateTime<Utc>,
    pub request_id: String,          // 唯一请求ID
    pub endpoint_id: String,         // 使用的目标端点ID
    pub endpoint_name: String,       // 端点显示名称
    pub client_ip: String,           // 客户端IP
    pub method: String,              // HTTP方法
    pub path: String,                // 请求路径
    pub status_code: u16,            // HTTP响应状态码
    pub duration_ms: u64,            // 请求处理时长
    pub request_size: u64,           // 请求体大小
    pub response_size: u64,          // 响应体大小
    pub is_stream: bool,             // 是否是流式请求
    pub input_tokens: Option<u64>,   // 输入Token数量（可选）
    pub output_tokens: Option<u64>,  // 输出Token数量（可选）
    pub cache_creation_input_tokens: Option<u64>, // 缓存创建Token数量（可选）
    pub cache_read_input_tokens: Option<u64>,     // 缓存读取Token数量（可选）
    pub model: Option<String>,       // 使用的模型
    pub error_message: Option<String>, // 错误信息(如果有)
    pub network_proxy_type: Option<String>, // 网络代理类型
    // 新增详细日志字段
    pub attempt_count: u32,          // 重试次数
    pub load_balancing_path: Option<String>, // 负载均衡路径记录
    pub client_request_headers: Option<String>, // 客户端请求headers（JSON格式）
    pub client_request_body: Option<String>,    // 客户端请求体（debug模式下完整记录，非debug模式下部分记录）
    pub server_request_headers: Option<String>, // 代理到服务器的请求headers（JSON格式）
    pub server_request_body: Option<String>,    // 代理到服务器的请求体（debug模式下完整记录）
    pub server_response_headers: Option<String>, // 服务器响应headers（JSON格式）
    pub server_response_body: Option<String>,    // 服务器响应体（完整记录）
    pub retry_details: Option<String>,           // 重试详情（JSON格式，包含每次尝试的结果）
    pub debug_mode: bool,            // 是否为debug模式记录
}

/// 重试详情记录
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RetryDetail {
    pub attempt: u32,
    pub endpoint_id: String,
    pub endpoint_name: String,
    pub duration_ms: u64,
    pub status_code: Option<u16>,
    pub error_message: Option<String>,
    pub timestamp: DateTime<Utc>,
}

/// 代理日志过滤器
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProxyLogFilter {
    pub endpoint_id: Option<String>,
    pub endpoint_name: Option<String>,  // 按端点名称过滤
    pub success_only: Option<bool>,
    pub time_range: Option<String>,
    pub method: Option<String>,         // HTTP方法过滤
    pub status_code_min: Option<u16>,   // 最小状态码
    pub status_code_max: Option<u16>,   // 最大状态码
    pub has_errors: Option<bool>,       // 是否有错误
    pub min_duration: Option<u64>,      // 最小响应时间(ms)
    pub max_duration: Option<u64>,      // 最大响应时间(ms)
    pub search_text: Option<String>,    // 全文搜索
    pub model: Option<String>,          // 按模型过滤
    pub debug_mode_only: Option<bool>,  // 仅显示debug模式日志
    pub retry_count_min: Option<u32>,   // 最小重试次数
    pub retry_count_max: Option<u32>,   // 最大重试次数
    pub exclude_model: Option<String>,  // 排除特定模型
}

/// 日志数据库配置
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LogDatabaseConfig {
    pub max_entries: u64,              // 最大存储条数
    pub cleanup_batch_size: u32,       // 清理批次大小
    pub auto_cleanup_enabled: bool,    // 是否启用自动清理
    pub cleanup_threshold_percent: u8, // 清理阈值百分比（超过max_entries的百分比时触发清理）
}

/// 数据库统计信息
#[derive(Debug, Clone, Serialize)]
pub struct DatabaseStats {
    pub total_logs: u64,
    pub total_endpoints: u64,
    pub oldest_log_timestamp: Option<String>,
    pub newest_log_timestamp: Option<String>,
    pub database_size_mb: f64,
}

/// 端点使用统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointUsageStats {
    pub endpoint_id: String,
    pub endpoint_name: String,
    pub requests: u64,
    pub successful_requests: u64,
    pub estimated_cost: f64,
    pub average_response_time: f64,
}

/// 按小时使用统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyUsageStats {
    pub hour: String,
    pub requests: u64,
    pub tokens: u64,
    pub cost: f64,
}

/// 模型使用统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelUsageStats {
    pub model: String,
    pub requests: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost: f64,
}

/// 使用统计数据
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProxyUsageStats {
    pub time_range: String,
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub estimated_cost: f64,
    pub average_response_time: f64,
    pub endpoint_breakdown: Vec<EndpointUsageStats>,
    pub hourly_breakdown: Vec<HourlyUsageStats>,
    pub model_breakdown: Vec<ModelUsageStats>,
}

/// 分页响应
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProxyLogPaginationResponse {
    pub items: Vec<ProxyLogEntry>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 端点统计信息
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EndpointStats {
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub average_response_time: f64,
    pub last_request_time: Option<DateTime<Utc>>,
    pub total_tokens: u64,
    pub estimated_cost: f64,
}

/// 代理统计汇总
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProxyStats {
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_cost_estimate: f64,      // 基于Token数量的成本估算
    pub average_response_time: f64,    // 平均响应时间(毫秒)
    pub requests_per_minute: f64,      // 每分钟请求数
    pub stream_requests: u64,          // 流式请求数量
    pub non_stream_requests: u64,      // 非流式请求数量
    pub endpoint_stats: HashMap<String, EndpointStats>, // 各端点统计
    pub last_updated: DateTime<Utc>,
}

impl Default for ProxyStats {
    fn default() -> Self {
        Self {
            total_requests: 0,
            successful_requests: 0,
            failed_requests: 0,
            total_input_tokens: 0,
            total_output_tokens: 0,
            total_cost_estimate: 0.0,
            average_response_time: 0.0,
            requests_per_minute: 0.0,
            stream_requests: 0,
            non_stream_requests: 0,
            endpoint_stats: HashMap::new(),
            last_updated: Utc::now(),
        }
    }
}

/// 实时统计快照
#[derive(Debug, Serialize, Clone)]
pub struct ProxyStatsSnapshot {
    pub timestamp: DateTime<Utc>,
    pub stats: ProxyStats,
}

impl Default for LoadBalancingConfig {
    fn default() -> Self {
        Self {
            strategy: LoadBalancingStrategy::Priority,
            retry_attempts: 2,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            level: LogLevel::Info,
            max_file_size_mb: 10,
            retention_days: 7,
        }
    }
}