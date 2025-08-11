# Claude Suite 本地代理服务设计文档

## 项目概述

为 Claude Suite 桌面应用设计并实现一个本地 Claude API 代理服务，支持网络代理穿透、完全透传请求、日志记录和使用统计。该代理服务运行在用户本地 Windows 环境，专为桌面应用场景优化，提升 Claude API 的可用性和可观测性。

## 核心架构

### 整体架构
```
本地应用/Claude CLI → 本地代理服务器(127.0.0.1:3128) → 网络代理(SOCKS5/HTTP) → Claude API /v1/messages
                        ↓
                   日志记录 + Token统计 + 故障转移
```

### 设计原则
- **桌面应用优化**：专为 Windows 桌面环境设计，运行在用户本地
- **轻量级**：最小化资源占用，快速启动，适合桌面应用资源限制
- **透明代理**：100%兼容 Claude API 规范，无需客户端修改
- **故障容错**：简单但有效的故障转移机制
- **代码隔离**：所有代理相关代码独立于现有模块，确保可维护性
- **UI 集成**：与现有中转站管理系统深度集成

## 功能特性

### 1. 网络代理支持

#### 支持的代理类型
```rust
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
```

#### HTTP客户端配置
- 使用 `reqwest::Client::builder()` 配置代理
- 支持 SOCKS5 代理：`reqwest::Proxy::socks5h()`
- 支持 HTTP/HTTPS 代理：`reqwest::Proxy::http()` 和 `reqwest::Proxy::https()`
- 支持代理认证：`.basic_auth(username, password)`

### 2. API端点支持

#### 唯一支持的端点
```
POST /v1/messages
```

#### 完全透传策略
- **完全复制请求Headers**：`x-api-key`, `anthropic-version`, `content-type`, `anthropic-beta`
- **跳过hop-by-hop headers**：`host`, `connection`, `transfer-encoding`, `content-length`
- **自动处理User-Agent**：使用代理服务标识

### 3. 流式和非流式响应支持

#### 流式检测逻辑
```rust
fn detect_streaming_request(body: &[u8]) -> Result<bool, serde_json::Error> {
    let json: serde_json::Value = serde_json::from_slice(body)?;
    Ok(json.get("stream").and_then(|v| v.as_bool()).unwrap_or(false))
}
```

#### 流式响应处理
- 透传响应状态码和Headers
- 设置SSE相关Headers：`content-type: text/event-stream`, `cache-control: no-cache`
- 创建流式响应体：`Body::from_stream(response.bytes_stream())`

#### 非流式响应处理
- 透传状态码和Headers
- 读取完整响应体并透传

### 4. 故障转移机制

#### 端点健康状态
```rust
enum EndpointHealth {
    Healthy,
    Degraded { consecutive_failures: u32 },
    Unhealthy { last_failure: DateTime<Utc> },
}
```

#### 故障策略
- **即时故障检测**：HTTP连接失败或5xx错误立即标记
- **退避算法**：失败端点暂停使用，按指数退避重试(5s, 30s, 2min, 10min)
- **自动恢复**：成功响应后立即恢复为健康状态
- **客户端透明**：故障转移对客户端完全透明

#### 负载均衡模式
- **优先级模式**：主端点优先，备用端点仅在主端点失败时使用
- **轮询模式**：多端点间轮询分发请求
- **权重模式**：按配置的权重分发请求

## 日志与统计系统

### 1. 日志系统设计

#### 日志结构
```rust
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProxyLogEntry {
    pub timestamp: DateTime<Utc>,
    pub request_id: String,          // UUID，用于关联请求和响应
    pub endpoint_id: String,         // 使用的目标端点ID
    pub client_ip: String,           // 客户端IP (本地通常是127.0.0.1)
    pub method: String,              // HTTP方法 (固定为POST)
    pub path: String,                // 固定为 /v1/messages
    pub status_code: u16,            // HTTP响应状态码
    pub duration_ms: u64,            // 请求处理时长
    pub request_size: u64,           // 请求体大小(字节)
    pub response_size: u64,          // 响应体大小(字节)
    pub is_stream: bool,             // 是否为流式请求
    pub input_tokens: Option<u32>,   // 输入Token数量
    pub output_tokens: Option<u32>,  // 输出Token数量
    pub model: Option<String>,       // 使用的模型
    pub error_message: Option<String>, // 错误信息(如果有)
    pub network_proxy_type: Option<String>, // 使用的网络代理类型
}
```

#### 日志记录策略
- **异步写入**：使用 `tokio::spawn` 非阻塞记录
- **内存缓冲**：缓存100条记录后批量写入数据库
- **定期刷新**：每10秒刷新缓冲区到数据库
- **文件轮转**：日志文件10MB轮转，保留最近7天

### 2. Token统计系统

#### 实时统计数据结构
```rust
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
```

#### Token解析和统计
```rust
// 从Claude API响应中提取Token使用量
pub fn extract_token_usage(response_body: &[u8]) -> Result<(u32, u32), serde_json::Error> {
    let json: serde_json::Value = serde_json::from_slice(response_body)?;
    
    let input_tokens = json
        .get("usage")
        .and_then(|u| u.get("input_tokens"))
        .and_then(|t| t.as_u64())
        .unwrap_or(0) as u32;
        
    let output_tokens = json
        .get("usage")
        .and_then(|u| u.get("output_tokens"))
        .and_then(|t| t.as_u64())
        .unwrap_or(0) as u32;
    
    Ok((input_tokens, output_tokens))
}
```

### 3. 实时统计收集器

#### 内存统计收集器
```rust
pub struct ProxyStatsCollector {
    current_stats: Arc<RwLock<ProxyRealtimeStats>>,
    recent_requests: Arc<RwLock<VecDeque<ProxyLogEntry>>>, // 最近1000条请求
    stats_history: Arc<RwLock<VecDeque<ProxyStatsSnapshot>>>, // 最近24小时的统计快照
}

#[derive(Debug, Serialize, Clone)]
pub struct ProxyRealtimeStats {
    pub current_time: DateTime<Utc>,
    pub uptime_seconds: u64,
    pub total_requests: u64,
    pub requests_last_minute: u64,
    pub requests_last_hour: u64,
    pub success_rate_last_hour: f64,
    pub average_response_time_last_hour: f64,
    pub active_endpoints: Vec<String>,
    pub current_requests_per_minute: f64,
    pub tokens_per_minute: f64,
    pub estimated_hourly_cost: f64,
    pub endpoint_health: HashMap<String, EndpointHealthStatus>,
}
```

#### 统计更新机制
- **请求时更新**：每个请求完成时立即更新内存统计
- **定期计算**：每分钟重新计算实时指标
- **数据清理**：定期清理过期数据，保持内存效率

## 数据存储设计

### 数据库Schema
```sql
-- 代理日志表
CREATE TABLE IF NOT EXISTS proxy_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp DATETIME NOT NULL,
    request_id TEXT NOT NULL,
    endpoint_id TEXT NOT NULL,
    client_ip TEXT NOT NULL,
    status_code INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    request_size INTEGER NOT NULL,
    response_size INTEGER NOT NULL,
    is_stream BOOLEAN NOT NULL,
    input_tokens INTEGER,
    output_tokens INTEGER,
    model TEXT,
    error_message TEXT,
    network_proxy_type TEXT,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

-- 代理统计汇总表（按小时聚合）
CREATE TABLE IF NOT EXISTS proxy_stats_hourly (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    hour_start DATETIME NOT NULL,
    endpoint_id TEXT NOT NULL,
    total_requests INTEGER DEFAULT 0,
    successful_requests INTEGER DEFAULT 0,
    failed_requests INTEGER DEFAULT 0,
    total_input_tokens INTEGER DEFAULT 0,
    total_output_tokens INTEGER DEFAULT 0,
    total_duration_ms INTEGER DEFAULT 0,
    stream_requests INTEGER DEFAULT 0,
    UNIQUE(hour_start, endpoint_id)
);

-- 索引优化
CREATE INDEX IF NOT EXISTS idx_proxy_logs_timestamp ON proxy_logs(timestamp);
CREATE INDEX IF NOT EXISTS idx_proxy_logs_endpoint ON proxy_logs(endpoint_id);
CREATE INDEX IF NOT EXISTS idx_proxy_logs_status ON proxy_logs(status_code);
CREATE INDEX IF NOT EXISTS idx_proxy_stats_hourly_time ON proxy_stats_hourly(hour_start);
```

### 查询功能
- **实时查询**：从内存获取当前统计状态
- **历史查询**：支持任意时间范围的汇总统计
- **详细日志**：分页查询，支持多条件过滤
- **数据导出**：支持JSON/CSV格式导出

## 配置管理

### 配置文件结构 (`~/.claude/proxy.json`)
```json
{
  "local_proxy": {
    "enabled": false,
    "host": "127.0.0.1", 
    "port": 3128
  },
  "endpoints": [
    {
      "id": "primary",
      "name": "Official API",
      "url": "https://api.anthropic.com/v1/messages",
      "priority": 1,
      "weight": 100,
      "timeout_ms": 30000,
      "network_proxy": {
        "enabled": true,
        "proxy_type": {
          "Socks5": {
            "host": "127.0.0.1",
            "port": 7890,
            "username": null,
            "password": null
          }
        }
      }
    },
    {
      "id": "backup", 
      "name": "Backup API",
      "url": "https://backup.anthropic.com/v1/messages",
      "priority": 2,
      "weight": 50,
      "timeout_ms": 30000,
      "network_proxy": {
        "enabled": false,
        "proxy_type": "Direct"
      }
    }
  ],
  "load_balancing": {
    "strategy": "priority",
    "retry_attempts": 2
  },
  "logging": {
    "level": "info",
    "max_file_size_mb": 10,
    "retention_days": 7
  }
}
```

### 扩展现有ProviderConfig
```rust
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub description: String,
    pub base_url: String,
    pub auth_token: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
    
    // 新增：网络代理配置
    pub network_proxy: Option<NetworkProxy>,
    
    // 新增：代理服务配置
    pub proxy_priority: Option<u32>,
    pub proxy_weight: Option<u32>,
    pub proxy_enabled: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NetworkProxy {
    pub proxy_type: ProxyType,
    pub enabled: bool,
}
```

## 代码架构设计

### 文件结构（完全独立）

#### 后端代码结构
```
src-tauri/src/
├── proxy/                    // 新建：代理服务完整模块
│   ├── mod.rs               // 模块入口和公共接口
│   ├── types.rs             // 代理相关的所有数据结构
│   ├── config.rs            // 代理配置管理
│   ├── server.rs            // HTTP代理服务器
│   ├── client.rs            // HTTP客户端（支持网络代理）
│   ├── endpoint_manager.rs  // 端点管理和故障转移
│   ├── request_handler.rs   // 请求处理和透传逻辑
│   ├── stats_collector.rs   // 统计数据收集器
│   ├── logger.rs            // 日志记录器
│   ├── database.rs          // 代理专用数据库操作
│   └── utils.rs             // 代理服务工具函数
├── commands/
│   └── proxy.rs             // 新建：代理相关的所有Tauri命令
└── main.rs                  // 修改：注册代理模块和命令
```

#### 前端代码结构
```
src/
├── components/
│   ├── proxy/               // 新建：代理相关UI组件目录
│   │   ├── ProxyDashboard.tsx      // 代理服务总览面板
│   │   ├── ProxySettings.tsx       // 代理配置界面
│   │   ├── ProxyEndpointManager.tsx // 端点管理界面
│   │   ├── ProxyStatsViewer.tsx    // 统计数据查看器
│   │   ├── ProxyLogsViewer.tsx     // 日志查看器
│   │   ├── ProxyStatusIndicator.tsx // 代理状态指示器
│   │   └── ProxyControls.tsx       // 代理控制按钮组
│   └── Settings.tsx         // 修改：集成代理设置选项卡
├── hooks/
│   └── useProxy.ts          // 新建：代理服务相关的React hooks
├── types/
│   └── proxy.ts             // 新建：代理服务的TypeScript类型定义
└── lib/
    └── proxyApi.ts          // 新建：代理服务API调用封装
```

### 代码隔离策略

#### 1. 完全独立的代理模块
- **新建模块**：所有代理功能都在独立的 `proxy/` 模块中
- **独立命令**：新建 `commands/proxy.rs` 文件，不修改现有命令文件
- **独立数据库表**：代理相关数据使用独立的表，不影响现有schema
- **独立配置**：代理配置独立于现有provider配置

#### 2. 最小化现有代码修改
**仅需要修改的现有文件：**
- `src-tauri/src/main.rs`：注册代理模块和命令
- `src/components/Settings.tsx`：添加代理设置选项卡
- `src-tauri/Cargo.toml`：添加代理所需依赖

**绝不修改的现有文件：**
- `src-tauri/src/commands/provider.rs`：保持原样
- `src-tauri/src/commands/usage.rs`：保持原样
- `src-tauri/src/commands/claude.rs`：保持原样
- 其他所有现有业务逻辑文件

#### 3. 接口隔离
```rust
// src-tauri/src/proxy/mod.rs - 模块公共接口
pub mod types;
pub mod config;
pub mod server;
pub mod client;
pub mod endpoint_manager;
pub mod request_handler;
pub mod stats_collector;
pub mod logger;
pub mod database;
pub mod utils;

// 对外暴露的核心接口
pub use types::*;
pub use config::ProxyConfig;
pub use server::ProxyServer;
pub use stats_collector::ProxyStatsCollector;

// 代理服务管理器（单例）
pub struct ProxyManager {
    server: Option<ProxyServer>,
    stats_collector: ProxyStatsCollector,
    config: ProxyConfig,
}

impl ProxyManager {
    pub fn new() -> Self { /* ... */ }
    pub async fn start(&mut self) -> Result<(), ProxyError> { /* ... */ }
    pub async fn stop(&mut self) -> Result<(), ProxyError> { /* ... */ }
    pub fn get_status(&self) -> ProxyStatus { /* ... */ }
    pub async fn reload_config(&mut self) -> Result<(), ProxyError> { /* ... */ }
}
```

### Tauri命令接口（完全独立）

#### 所有代理命令都在新文件 `commands/proxy.rs` 中
```rust
// src-tauri/src/commands/proxy.rs - 完全新建的文件

use crate::proxy::{ProxyManager, ProxyError, ProxyStatus, ProxyConfig, ProxyEndpoint, 
                   ProxyUsageStats, ProxyLogEntry, ProxyLogFilter, ProxyRealtimeStats};
use tauri::{command, AppHandle, Manager};
use std::sync::Arc;
use tokio::sync::Mutex;

// 全局代理管理器状态
type ProxyManagerState = Arc<Mutex<Option<ProxyManager>>>;

// 代理服务控制命令
#[command]
pub async fn proxy_start(app: AppHandle) -> Result<ProxyStatus, String> {
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    
    if manager_guard.is_none() {
        *manager_guard = Some(ProxyManager::new());
    }
    
    let manager = manager_guard.as_mut().unwrap();
    manager.start().await.map_err(|e| e.to_string())?;
    Ok(manager.get_status())
}

#[command]
pub async fn proxy_stop(app: AppHandle) -> Result<String, String> {
    let proxy_manager_state = app.state::<ProxyManagerState>();
    let mut manager_guard = proxy_manager_state.lock().await;
    
    if let Some(manager) = manager_guard.as_mut() {
        manager.stop().await.map_err(|e| e.to_string())?;
        *manager_guard = None;
    }
    
    Ok("代理服务已停止".to_string())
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
pub async fn proxy_get_config() -> Result<ProxyConfig, String> {
    ProxyConfig::load().await.map_err(|e| e.to_string())
}

#[command]
pub async fn proxy_save_config(config: ProxyConfig) -> Result<String, String> {
    config.save().await.map_err(|e| e.to_string())?;
    Ok("代理配置已保存".to_string())
}

#[command]
pub async fn proxy_add_endpoint(endpoint: ProxyEndpoint) -> Result<String, String> {
    let mut config = ProxyConfig::load().await.map_err(|e| e.to_string())?;
    config.add_endpoint(endpoint).map_err(|e| e.to_string())?;
    config.save().await.map_err(|e| e.to_string())?;
    Ok("端点已添加".to_string())
}

#[command]
pub async fn proxy_remove_endpoint(id: String) -> Result<String, String> {
    let mut config = ProxyConfig::load().await.map_err(|e| e.to_string())?;
    config.remove_endpoint(&id).map_err(|e| e.to_string())?;
    config.save().await.map_err(|e| e.to_string())?;
    Ok("端点已删除".to_string())
}

#[command]
pub async fn proxy_test_endpoint(endpoint: ProxyEndpoint) -> Result<String, String> {
    crate::proxy::client::test_endpoint_connection(endpoint)
        .await
        .map_err(|e| e.to_string())
}

// 代理统计查询命令
#[command]
pub async fn proxy_get_usage_stats(time_range: Option<String>) -> Result<ProxyUsageStats, String> {
    let database = crate::proxy::database::ProxyDatabase::new().await.map_err(|e| e.to_string())?;
    database.get_usage_stats(time_range).await.map_err(|e| e.to_string())
}

#[command]
pub async fn proxy_get_logs(
    limit: Option<u32>,
    offset: Option<u32>,
    filter: Option<ProxyLogFilter>,
) -> Result<Vec<ProxyLogEntry>, String> {
    let database = crate::proxy::database::ProxyDatabase::new().await.map_err(|e| e.to_string())?;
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
    format: String,
    time_range: String,
    file_path: String,
) -> Result<String, String> {
    let database = crate::proxy::database::ProxyDatabase::new().await.map_err(|e| e.to_string())?;
    database.export_logs(format, time_range, file_path)
        .await
        .map_err(|e| e.to_string())
}

// 初始化代理状态
pub fn init_proxy_state() -> ProxyManagerState {
    Arc::new(Mutex::new(None))
}
```

### main.rs 的最小化修改
```rust
// src-tauri/src/main.rs - 仅添加必要的注册代码

mod proxy; // 新增：注册代理模块
mod commands;

use commands::proxy as proxy_commands; // 新增：导入代理命令

fn main() {
    tauri::Builder::default()
        .manage(proxy_commands::init_proxy_state()) // 新增：初始化代理状态
        .invoke_handler(tauri::generate_handler![
            // 现有命令保持不变...
            commands::claude::get_projects,
            commands::provider::get_provider_presets,
            commands::usage::get_usage_stats,
            // ... 其他现有命令 ...
            
            // 新增：代理命令
            proxy_commands::proxy_start,
            proxy_commands::proxy_stop,
            proxy_commands::proxy_get_status,
            proxy_commands::proxy_reload_config,
            proxy_commands::proxy_get_config,
            proxy_commands::proxy_save_config,
            proxy_commands::proxy_add_endpoint,
            proxy_commands::proxy_remove_endpoint,
            proxy_commands::proxy_test_endpoint,
            proxy_commands::proxy_get_usage_stats,
            proxy_commands::proxy_get_logs,
            proxy_commands::proxy_get_realtime_stats,
            proxy_commands::proxy_export_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

### 前端组件结构（完全独立）

#### React hooks封装 (`hooks/useProxy.ts`)
```typescript
// src/hooks/useProxy.ts - 新建文件

import { invoke } from '@tauri-apps/api/tauri';
import { useState, useEffect } from 'react';
import type { 
  ProxyStatus, 
  ProxyConfig, 
  ProxyUsageStats, 
  ProxyLogEntry, 
  ProxyRealtimeStats,
  ProxyEndpoint,
  ProxyLogFilter
} from '../types/proxy';

// 代理服务状态管理
export function useProxyStatus() {
  const [status, setStatus] = useState<ProxyStatus | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const refreshStatus = async () => {
    try {
      setIsLoading(true);
      const result = await invoke<ProxyStatus | null>('proxy_get_status');
      setStatus(result);
    } catch (error) {
      console.error('获取代理状态失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const startProxy = async () => {
    try {
      const result = await invoke<ProxyStatus>('proxy_start');
      setStatus(result);
      return result;
    } catch (error) {
      console.error('启动代理失败:', error);
      throw error;
    }
  };

  const stopProxy = async () => {
    try {
      await invoke<string>('proxy_stop');
      setStatus(null);
    } catch (error) {
      console.error('停止代理失败:', error);
      throw error;
    }
  };

  useEffect(() => {
    refreshStatus();
    // 定期刷新状态
    const interval = setInterval(refreshStatus, 5000);
    return () => clearInterval(interval);
  }, []);

  return { status, isLoading, refreshStatus, startProxy, stopProxy };
}

// 代理配置管理
export function useProxyConfig() {
  const [config, setConfig] = useState<ProxyConfig | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const loadConfig = async () => {
    try {
      setIsLoading(true);
      const result = await invoke<ProxyConfig>('proxy_get_config');
      setConfig(result);
    } catch (error) {
      console.error('加载代理配置失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const saveConfig = async (newConfig: ProxyConfig) => {
    try {
      await invoke<string>('proxy_save_config', { config: newConfig });
      setConfig(newConfig);
    } catch (error) {
      console.error('保存代理配置失败:', error);
      throw error;
    }
  };

  const addEndpoint = async (endpoint: ProxyEndpoint) => {
    try {
      await invoke<string>('proxy_add_endpoint', { endpoint });
      await loadConfig(); // 重新加载配置
    } catch (error) {
      console.error('添加端点失败:', error);
      throw error;
    }
  };

  const removeEndpoint = async (id: string) => {
    try {
      await invoke<string>('proxy_remove_endpoint', { id });
      await loadConfig(); // 重新加载配置
    } catch (error) {
      console.error('删除端点失败:', error);
      throw error;
    }
  };

  useEffect(() => {
    loadConfig();
  }, []);

  return { config, isLoading, loadConfig, saveConfig, addEndpoint, removeEndpoint };
}

// 代理统计数据
export function useProxyStats(timeRange = '24h') {
  const [usageStats, setUsageStats] = useState<ProxyUsageStats | null>(null);
  const [realtimeStats, setRealtimeStats] = useState<ProxyRealtimeStats | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const loadUsageStats = async (range?: string) => {
    try {
      setIsLoading(true);
      const result = await invoke<ProxyUsageStats>('proxy_get_usage_stats', { 
        timeRange: range || timeRange 
      });
      setUsageStats(result);
    } catch (error) {
      console.error('加载使用统计失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const loadRealtimeStats = async () => {
    try {
      const result = await invoke<ProxyRealtimeStats | null>('proxy_get_realtime_stats');
      setRealtimeStats(result);
    } catch (error) {
      console.error('加载实时统计失败:', error);
    }
  };

  useEffect(() => {
    loadUsageStats();
    loadRealtimeStats();
    
    // 定期更新实时统计
    const interval = setInterval(loadRealtimeStats, 3000);
    return () => clearInterval(interval);
  }, [timeRange]);

  return { usageStats, realtimeStats, isLoading, loadUsageStats, loadRealtimeStats };
}

// 代理日志管理
export function useProxyLogs() {
  const [logs, setLogs] = useState<ProxyLogEntry[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [totalCount, setTotalCount] = useState(0);

  const loadLogs = async (
    limit = 100, 
    offset = 0, 
    filter?: ProxyLogFilter
  ) => {
    try {
      setIsLoading(true);
      const result = await invoke<ProxyLogEntry[]>('proxy_get_logs', { 
        limit, 
        offset, 
        filter 
      });
      setLogs(result);
    } catch (error) {
      console.error('加载日志失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const exportLogs = async (format: 'json' | 'csv', timeRange: string, filePath: string) => {
    try {
      const result = await invoke<string>('proxy_export_logs', { 
        format, 
        timeRange, 
        filePath 
      });
      return result;
    } catch (error) {
      console.error('导出日志失败:', error);
      throw error;
    }
  };

  useEffect(() => {
    loadLogs();
  }, []);

  return { logs, isLoading, totalCount, loadLogs, exportLogs };
}
```

#### TypeScript类型定义 (`types/proxy.ts`)
```typescript
// src/types/proxy.ts - 新建文件

export interface ProxyStatus {
  is_running: boolean;
  host: string;
  port: number;
  uptime_seconds?: number;
  active_endpoints: string[];
  total_requests: number;
}

export interface ProxyConfig {
  local_proxy: {
    enabled: boolean;
    host: string;
    port: number;
  };
  endpoints: ProxyEndpoint[];
  load_balancing: {
    strategy: 'priority' | 'round_robin' | 'weighted';
    retry_attempts: number;
  };
  logging: {
    level: 'debug' | 'info' | 'warn' | 'error';
    max_file_size_mb: number;
    retention_days: number;
  };
}

export interface ProxyEndpoint {
  id: string;
  name: string;
  url: string;
  priority: number;
  weight: number;
  timeout_ms: number;
  network_proxy?: NetworkProxy;
}

export interface NetworkProxy {
  enabled: boolean;
  proxy_type: ProxyType;
}

export type ProxyType =
  | { Http: { host: string; port: number; username?: string; password?: string } }
  | { Socks5: { host: string; port: number; username?: string; password?: string } }
  | 'Direct';

export interface ProxyLogEntry {
  timestamp: string;
  request_id: string;
  endpoint_id: string;
  client_ip: string;
  method: string;
  path: string;
  status_code: number;
  duration_ms: number;
  request_size: number;
  response_size: number;
  is_stream: boolean;
  input_tokens?: number;
  output_tokens?: number;
  model?: string;
  error_message?: string;
  network_proxy_type?: string;
}

export interface ProxyLogFilter {
  endpoint_id?: string;
  status_code?: number;
  min_duration?: number;
  max_duration?: number;
  has_error?: boolean;
  is_stream?: boolean;
}

export interface ProxyUsageStats {
  time_range: string;
  total_requests: number;
  successful_requests: number;
  failed_requests: number;
  total_input_tokens: number;
  total_output_tokens: number;
  estimated_cost: number;
  average_response_time: number;
  endpoint_breakdown: EndpointUsage[];
  hourly_breakdown: HourlyUsage[];
  model_breakdown: ModelUsage[];
}

export interface ProxyRealtimeStats {
  current_time: string;
  uptime_seconds: number;
  total_requests: number;
  requests_last_minute: number;
  requests_last_hour: number;
  success_rate_last_hour: number;
  average_response_time_last_hour: number;
  active_endpoints: string[];
  current_requests_per_minute: number;
  tokens_per_minute: number;
  estimated_hourly_cost: number;
  endpoint_health: Record<string, EndpointHealthStatus>;
}

export interface EndpointUsage {
  endpoint_id: string;
  endpoint_name: string;
  requests: number;
  success_rate: number;
  average_response_time: number;
  total_tokens: number;
}

export interface HourlyUsage {
  hour: string;
  requests: number;
  tokens: number;
  cost: number;
}

export interface ModelUsage {
  model: string;
  requests: number;
  input_tokens: number;
  output_tokens: number;
  cost: number;
}

export type EndpointHealthStatus = 'healthy' | 'degraded' | 'unhealthy';
```

#### API调用封装 (`lib/proxyApi.ts`)
```typescript
// src/lib/proxyApi.ts - 新建文件

import { invoke } from '@tauri-apps/api/tauri';
import type {
  ProxyStatus,
  ProxyConfig,
  ProxyEndpoint,
  ProxyUsageStats,
  ProxyLogEntry,
  ProxyLogFilter,
  ProxyRealtimeStats
} from '../types/proxy';

// 代理服务控制 API
export const proxyApi = {
  // 服务控制
  async start(): Promise<ProxyStatus> {
    return await invoke('proxy_start');
  },

  async stop(): Promise<string> {
    return await invoke('proxy_stop');
  },

  async getStatus(): Promise<ProxyStatus | null> {
    return await invoke('proxy_get_status');
  },

  async reloadConfig(): Promise<string> {
    return await invoke('proxy_reload_config');
  },

  // 配置管理
  async getConfig(): Promise<ProxyConfig> {
    return await invoke('proxy_get_config');
  },

  async saveConfig(config: ProxyConfig): Promise<string> {
    return await invoke('proxy_save_config', { config });
  },

  async addEndpoint(endpoint: ProxyEndpoint): Promise<string> {
    return await invoke('proxy_add_endpoint', { endpoint });
  },

  async removeEndpoint(id: string): Promise<string> {
    return await invoke('proxy_remove_endpoint', { id });
  },

  async testEndpoint(endpoint: ProxyEndpoint): Promise<string> {
    return await invoke('proxy_test_endpoint', { endpoint });
  },

  // 统计查询
  async getUsageStats(timeRange?: string): Promise<ProxyUsageStats> {
    return await invoke('proxy_get_usage_stats', { timeRange });
  },

  async getLogs(
    limit?: number,
    offset?: number,
    filter?: ProxyLogFilter
  ): Promise<ProxyLogEntry[]> {
    return await invoke('proxy_get_logs', { limit, offset, filter });
  },

  async getRealtimeStats(): Promise<ProxyRealtimeStats | null> {
    return await invoke('proxy_get_realtime_stats');
  },

  async exportLogs(
    format: 'json' | 'csv',
    timeRange: string,
    filePath: string
  ): Promise<string> {
    return await invoke('proxy_export_logs', { format, timeRange, filePath });
  }
};

// 类型守卫和工具函数
export const proxyUtils = {
  isProxyRunning(status: ProxyStatus | null): boolean {
    return status?.is_running ?? false;
  },

  formatDuration(ms: number): string {
    if (ms < 1000) return `${ms}ms`;
    if (ms < 60000) return `${(ms / 1000).toFixed(1)}s`;
    return `${(ms / 60000).toFixed(1)}m`;
  },

  formatTokens(tokens: number): string {
    if (tokens < 1000) return `${tokens}`;
    if (tokens < 1000000) return `${(tokens / 1000).toFixed(1)}K`;
    return `${(tokens / 1000000).toFixed(1)}M`;
  },

  formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes}B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)}KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)}MB`;
  }
};
```

## UI集成策略

### 与中转站管理系统集成
代理服务的所有UI功能都将集成到现有的`RelayStationManager`组件中，作为中转站管理的核心功能：

1. **本地代理服务卡片**：在中转站管理主界面顶部显示本地代理服务状态
2. **统一管理界面**：本地代理和远程中转站在同一界面中管理
3. **配置界面**：通过中转站管理的设置功能进行代理配置
4. **统计和日志**：集成到中转站管理的统计和日志系统

### 桌面应用UI优化
- **原生窗口组件**：使用Tauri原生窗口API
- **响应式布局**：针对桌面屏幕尺寸优化（最小1024x768）
- **快捷键支持**：集成到应用的快捷键系统
- **系统托盘集成**：代理状态可在系统托盘中查看
- **Windows主题适配**：支持Windows 10/11的亮色/暗色主题

## 技术栈（独立依赖）

### 核心依赖（仅新增，不影响现有依赖）
```toml
# src-tauri/Cargo.toml - 仅添加代理所需的新依赖

[dependencies]
# 现有依赖保持不变...

# 新增：代理服务所需依赖
axum = "0.7"                    # HTTP服务器框架
reqwest = { version = "0.11", features = ["json", "stream", "socks"] }  # HTTP客户端，支持代理
tower = "0.4"                   # 中间件框架
dashmap = "5.5"                 # 并发HashMap，用于缓存
```

## 实现优先级和开发计划

### 第一阶段：核心功能（MVP）
1. **基础代理服务** (`proxy/server.rs`, `proxy/client.rs`)
   - HTTP代理服务器（127.0.0.1:3128）
   - 支持POST /v1/messages透传
   - 基本的网络代理支持（SOCKS5/HTTP）

2. **配置管理** (`proxy/config.rs`, `proxy/types.rs`)
   - 代理配置文件读写
   - 端点配置管理
   - 网络代理配置

3. **基础命令** (`commands/proxy.rs`)
   - 启动/停止代理服务
   - 获取代理状态
   - 配置管理命令

### 第二阶段：故障转移和统计
4. **端点管理** (`proxy/endpoint_manager.rs`)
   - 多端点支持
   - 简单的故障转移
   - 负载均衡策略

5. **日志记录** (`proxy/logger.rs`, `proxy/database.rs`)
   - 异步日志记录
   - SQLite数据存储
   - 基础统计收集

### 第三阶段：桌面应用UI集成
6. **统计系统** (`proxy/stats_collector.rs`)
   - 实时统计收集
   - Token使用量解析
   - 历史数据聚合

7. **中转站管理集成** (修改现有`RelayStationManager`)
   - 在中转站管理界面添加本地代理服务卡片
   - 集成代理控制按钮和状态显示
   - 统一的配置和统计界面

## 部署和集成策略

### 开发环境集成
1. **代码隔离**：所有代理代码在独立模块中
2. **功能开关**：可以通过配置完全禁用代理功能
3. **向后兼容**：不影响现有任何功能

### 桌面应用部署
1. **渐进式发布**：可以分阶段启用代理功能
2. **故障隔离**：代理服务失败不影响主应用
3. **资源控制**：代理服务资源占用可控
4. **Windows兼容性**：支持Windows 10/11系统
5. **自动更新**：集成到应用的自动更新系统

## 可维护性保证

### 代码组织
- **完全隔离**：所有代理代码在独立目录中
- **接口清晰**：模块间通过明确的接口通信
- **单一职责**：每个模块只负责特定功能

### 测试策略
- **单元测试**：每个代理模块独立测试
- **集成测试**：代理服务与主应用的集成测试
- **桌面应用测试**：Windows环境下的完整功能测试
- **性能测试**：确保代理服务不影响桌面应用性能

### 文档和维护
- **API文档**：所有代理API的详细文档
- **配置文档**：代理配置选项说明
- **故障排查**：常见问题和解决方案

## 风险评估和缓解

### 技术风险
- **性能影响**：通过异步处理和资源限制缓解
- **稳定性风险**：通过完全隔离和故障恢复缓解
- **Windows兼容性风险**：通过充分的平台测试缓解

### 维护风险
- **代码复杂度**：通过模块化设计和清晰接口缓解
- **功能耦合**：通过严格的代码隔离策略缓解
- **更新风险**：通过独立版本管理和渐进式更新缓解

---

*本设计文档针对 Claude Suite 桌面应用进行优化，确保了代理功能的完全独立性和可维护性，所有新增代码都不会影响现有系统的稳定性和可维护性。代理服务将完全集成到中转站管理系统中，为用户提供统一的API管理体验。*