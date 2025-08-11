// proxy/constants.rs - 代理模块通用常量定义

/// 代理数据库文件名
pub const DATABASE_NAME: &str = "proxy_data.db";

/// 默认代理服务器配置
pub mod defaults {
    /// 默认代理服务器主机地址
    pub const PROXY_HOST: &str = "127.0.0.1";
    
    /// 默认代理服务器端口
    pub const PROXY_PORT: u16 = 3128;
    
    /// 默认请求超时时间（毫秒）
    pub const REQUEST_TIMEOUT_MS: u64 = 30000;
    
    /// 默认端点权重
    pub const DEFAULT_WEIGHT: u32 = 100;
    
    /// 默认端点优先级
    pub const DEFAULT_PRIORITY: u32 = 10;
    
    /// 默认重试次数
    pub const DEFAULT_RETRY_ATTEMPTS: u32 = 2;
    
    /// 默认日志保留天数
    pub const DEFAULT_LOG_RETENTION_DAYS: u32 = 7;
    
    /// 默认日志文件大小限制（MB）
    pub const DEFAULT_LOG_MAX_SIZE_MB: u32 = 10;
    
    /// 默认日志最大条目数
    pub const DEFAULT_LOG_MAX_ENTRIES: u64 = 100000;
    
    /// 默认日志清理批次大小
    pub const DEFAULT_LOG_CLEANUP_BATCH_SIZE: u32 = 1000;
    
    /// 默认日志清理阈值百分比
    pub const DEFAULT_LOG_CLEANUP_THRESHOLD_PERCENT: u8 = 90;
}

/// 应用程序目录相关常量
pub mod app_dirs {
    /// 应用程序数据目录名称
    pub const APP_DATA_DIR_NAME: &str = "claude.suite.app";
}