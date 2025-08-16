// src/lib/proxyApi.ts - 代理服务API调用封装

import { invoke } from '@tauri-apps/api/core';
import type {
  ProxyStatus,
  ProxyConfig,
  ProxyEndpoint,
  ProxyUsageStats,
  ProxyLogEntry,
  ProxyLogFilter,
  ProxyRealtimeStats,
  PreLogEntry,
  LogDatabaseConfig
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

  async updateEndpoint(endpoint: ProxyEndpoint): Promise<string> {
    return await invoke('proxy_update_endpoint', { endpoint });
  },

  async testEndpoint(endpoint: ProxyEndpoint): Promise<string> {
    return await invoke('proxy_test_endpoint', { endpoint });
  },

  // 中转站导入相关
  async importRelayStationAsEndpoint(
    stationId: string, 
    tokenId: string,
    endpointConfig: {
      name?: string;
      priority?: number;
      weight?: number;
      enabled?: boolean;
    }
  ): Promise<ProxyEndpoint> {
    return await invoke('proxy_import_relay_station', { 
      stationId, 
      tokenId, 
      endpointConfig 
    });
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
  },

  // 获取可用模型列表
  async getAvailableModels(): Promise<string[]> {
    return await invoke('proxy_get_available_models');
  },

  // 获取日志总数
  async getLogsCount(filter?: ProxyLogFilter): Promise<number> {
    return await invoke('proxy_get_logs_count', { filter });
  },

  // 预日志相关API
  async getPreLogs(): Promise<PreLogEntry[]> {
    return await invoke('proxy_get_pre_logs');
  },

  async getPreLogById(requestId: string): Promise<PreLogEntry | null> {
    return await invoke('proxy_get_pre_log_by_id', { request_id: requestId });
  },

  async cleanupOldPreLogs(hoursAgo: number): Promise<number> {
    return await invoke('proxy_cleanup_old_pre_logs', { hours_ago: hoursAgo });
  },

  // Claude settings 状态管理
  async getClaudeSettingsStatus(): Promise<any> {
    return await invoke('proxy_get_claude_settings_status');
  },

  // 日志配置管理
  async getLogConfig(): Promise<LogDatabaseConfig> {
    return await invoke('proxy_get_log_config');
  },

  async updateLogConfig(config: LogDatabaseConfig): Promise<string> {
    return await invoke('proxy_update_log_config', { config });
  },

  async cleanupOldLogs(daysToKeep: number): Promise<number> {
    return await invoke('proxy_cleanup_old_logs', { daysToKeep });
  },

  async getDatabaseStats(): Promise<any> {
    return await invoke('proxy_get_database_stats');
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
  },

  formatUptime(seconds: number): string {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const secs = seconds % 60;
    
    if (hours > 0) {
      return `${hours}h ${minutes}m ${secs}s`;
    } else if (minutes > 0) {
      return `${minutes}m ${secs}s`;
    } else {
      return `${secs}s`;
    }
  }
};