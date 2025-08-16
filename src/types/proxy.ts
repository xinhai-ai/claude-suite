// src/types/proxy.ts - 代理服务的TypeScript类型定义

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
    skip_local_auth?: boolean; // 新增：跳过本地token鉴权（可选，向后兼容）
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
  // 全局网络代理设置，所有端点共享
  global_network_proxy?: NetworkProxyConfig;
}

export interface ProxyEndpoint {
  id: string;
  name: string;
  url: string;
  api_key: string; // 保持向后兼容，现在使用auth_config代替
  priority: number;
  weight: number;
  timeout_ms: number;
  enabled: boolean;
  network_proxy?: NetworkProxyConfig;
  // 新增认证信息
  auth_config?: ProxyAuthConfig;
}

export interface ProxyAuthConfig {
  auth_type: 'api_key' | 'bearer_token' | 'custom_header';
  header_name?: string; // 自定义header名称，默认为 x-api-key
  token: string;
  // 关联的中转站信息（如果是从中转站导入的）
  relay_station_id?: string;
  relay_station_token_id?: string;
  // 标识是否来自自定义中转站（不需要添加sk-前缀）
  is_custom_relay_token?: boolean;
}

export interface NetworkProxyConfig {
  proxy_type: 'Http' | 'Https' | 'Socks5';
  host: string;
  port: number;
  username?: string;
  password?: string;
  use_tls: boolean;
}

export interface ProxyLogEntry {
  timestamp: string;
  request_id: string;
  endpoint_id: string;
  endpoint_name: string;  // 新增：端点名称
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
  cache_creation_input_tokens?: number;  // 新增：缓存创建消耗的token
  cache_read_input_tokens?: number;      // 新增：缓存读取消耗的token
  model?: string;
  error_message?: string;
  network_proxy_type?: string;
  // 新增：增强日志字段
  attempt_count?: number;  // 重试次数
  load_balancing_path?: string;  // 负载均衡路径记录
  client_request_headers?: string;  // 客户端请求headers（JSON格式）
  client_request_body?: string;  // 客户端请求体
  server_request_headers?: string;  // 代理到服务器的请求headers
  server_request_body?: string;  // 代理到服务器的请求体
  server_response_headers?: string;  // 服务器响应headers
  server_response_body?: string;  // 服务器响应体
  retry_details?: string;  // 重试详情（JSON格式）
  debug_mode?: boolean;  // 是否为debug模式记录
}

export interface ProxyLogFilter {
  endpoint_id?: string;
  endpoint_name?: string;  // 按端点名称过滤
  status_code?: number;
  status_code_min?: number;  // 最小状态码
  status_code_max?: number;  // 最大状态码
  min_duration?: number;
  max_duration?: number;
  has_error?: boolean;
  has_errors?: boolean;  // 是否有错误（后端使用）
  is_stream?: boolean;
  start_time?: string;
  end_time?: string;
  time_range?: string;  // 时间范围
  method?: string;  // HTTP方法过滤
  search_text?: string;  // 全文搜索
  model?: string;  // 按模型过滤
  debug_mode_only?: boolean;  // 仅显示debug模式日志
  retry_count_min?: number;  // 最小重试次数
  retry_count_max?: number;  // 最大重试次数
  success_only?: boolean;  // 仅显示成功请求
  exclude_model?: string;  // 排除特定模型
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

// 重试详情记录
export interface RetryDetail {
  attempt: number;
  endpoint_id: string;
  endpoint_name: string;
  duration_ms: number;
  status_code?: number;
  error_message?: string;
  timestamp: string;
}

// 日志数据库配置
export interface LogDatabaseConfig {
  max_entries: number;  // 最大存储条数
  cleanup_batch_size: number;  // 清理批次大小
  auto_cleanup_enabled: boolean;  // 是否启用自动清理
  cleanup_threshold_percent: number;  // 清理阈值百分比
}

export interface ProxyLogPaginationResponse {
  items: ProxyLogEntry[];
  total: number;
  page: number;
  page_size: number;
}

// 预日志相关类型定义
export interface PreLogEntry {
  request_id: string;
  timestamp: string;
  client_ip: string;
  method: string;
  path: string;
  is_stream: boolean;
  client_request_headers?: string;
  client_request_body?: string;
  model?: string;
  status: RequestStatus;
  status_updates: RequestStatusUpdate[];
  debug_mode: boolean;
}

export type RequestStatus = 
  | 'Received'
  | { Connecting: { endpoint_name: string; attempt: number } }
  | { WaitingResponse: { endpoint_name: string; attempt: number } }
  | { Streaming: { endpoint_name: string; bytes_sent: number; estimated_total?: number } }
  | { StreamingCompleted: { endpoint_name: string; total_bytes: number; duration_ms: number } }
  | 'Completed'
  | { Failed: { error: string } };

export interface RequestStatusUpdate {
  timestamp: string;
  status: RequestStatus;
  details?: string;
}