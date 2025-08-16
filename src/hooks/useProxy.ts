// src/hooks/useProxy.ts - 代理服务相关的React hooks

import { useState, useEffect, useCallback } from 'react';
import { proxyApi } from '@/lib/proxyApi';
import type { 
  ProxyStatus, 
  ProxyConfig, 
  ProxyUsageStats, 
  ProxyLogEntry, 
  ProxyRealtimeStats,
  ProxyEndpoint,
  ProxyLogFilter,
  LogDatabaseConfig
} from '@/types/proxy';

// 代理服务状态管理
export function useProxyStatus() {
  const [status, setStatus] = useState<ProxyStatus | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const refreshStatus = async () => {
    try {
      setIsLoading(true);
      const result = await proxyApi.getStatus();
      setStatus(result);
    } catch (error) {
      console.error('获取代理状态失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const startProxy = async () => {
    try {
      const result = await proxyApi.start();
      setStatus(result);
      return result;
    } catch (error) {
      console.error('启动代理失败:', error);
      throw error;
    }
  };

  const stopProxy = async () => {
    try {
      await proxyApi.stop();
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
      const result = await proxyApi.getConfig();
      setConfig(result);
    } catch (error) {
      console.error('加载代理配置失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const saveConfig = async (newConfig: ProxyConfig) => {
    try {
      await proxyApi.saveConfig(newConfig);
      setConfig(newConfig);
    } catch (error) {
      console.error('保存代理配置失败:', error);
      throw error;
    }
  };

  const addEndpoint = async (endpoint: ProxyEndpoint) => {
    try {
      console.log('useProxy.addEndpoint called with:', endpoint);
      const result = await proxyApi.addEndpoint(endpoint);
      console.log('proxyApi.addEndpoint result:', result);
      
      await loadConfig(); // 重新加载配置
      console.log('Config reloaded after adding endpoint');
    } catch (error) {
      console.error('添加端点失败 (useProxy):', error);
      throw error;
    }
  };

  const removeEndpoint = async (id: string) => {
    try {
      await proxyApi.removeEndpoint(id);
      await loadConfig(); // 重新加载配置
    } catch (error) {
      console.error('删除端点失败:', error);
      throw error;
    }
  };

  const updateEndpoint = async (endpoint: ProxyEndpoint) => {
    try {
      console.log('useProxy.updateEndpoint called with:', endpoint);
      const result = await proxyApi.updateEndpoint(endpoint);
      console.log('proxyApi.updateEndpoint result:', result);
      
      await loadConfig(); // 重新加载配置
      console.log('Config reloaded after updating endpoint');
    } catch (error) {
      console.error('更新端点失败 (useProxy):', error);
      throw error;
    }
  };

  useEffect(() => {
    loadConfig();
  }, []);

  return { config, isLoading, loadConfig, saveConfig, addEndpoint, updateEndpoint, removeEndpoint };
}

// 代理统计数据
export function useProxyStats(timeRange = '24h') {
  const [usageStats, setUsageStats] = useState<ProxyUsageStats | null>(null);
  const [realtimeStats, setRealtimeStats] = useState<ProxyRealtimeStats | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const loadUsageStats = async (range?: string) => {
    try {
      setIsLoading(true);
      const result = await proxyApi.getUsageStats(range || timeRange);
      setUsageStats(result);
    } catch (error) {
      console.error('加载使用统计失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const loadRealtimeStats = async () => {
    try {
      const result = await proxyApi.getRealtimeStats();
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
export function useProxyLogs(proxyRunning: boolean = false) {
  const [logs, setLogs] = useState<ProxyLogEntry[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [searchQuery, setSearchQuery] = useState('');
  const [filter, setFilter] = useState<ProxyLogFilter>({});
  const [currentPage, setCurrentPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);
  const [totalCount, setTotalCount] = useState(0);

  const loadLogs = useCallback(async (
    limit?: number, 
    offset?: number, 
    logFilter?: ProxyLogFilter
  ) => {
    try {
      setIsLoading(true);
      // 清空现有日志，确保加载新数据时不会累积
      setLogs([]);
      
      // 使用当前分页参数或传入参数
      const actualLimit = limit ?? pageSize;
      const actualOffset = offset ?? (currentPage - 1) * pageSize;
      
      // 合并搜索和过滤条件
      const combinedFilter: ProxyLogFilter = {
        ...filter,
        ...logFilter,
        ...(searchQuery && { search_text: searchQuery })
      };

      // 并行获取日志和总数
      const [logs, totalCount] = await Promise.all([
        proxyApi.getLogs(actualLimit, actualOffset, combinedFilter),
        proxyApi.getLogsCount(combinedFilter)
      ]);
      
      setLogs(logs);
      setTotalCount(totalCount);
    } catch (error) {
      console.error('加载日志失败:', error);
    } finally {
      setIsLoading(false);
    }
  }, [filter, searchQuery, currentPage, pageSize]);

  const exportLogs = async (format: 'json' | 'csv', timeRange: string, filePath: string) => {
    try {
      const result = await proxyApi.exportLogs(format, timeRange, filePath);
      return result;
    } catch (error) {
      console.error('导出日志失败:', error);
      throw error;
    }
  };

  const updateFilter = (newFilter: Partial<ProxyLogFilter>) => {
    setFilter(prev => ({ ...prev, ...newFilter }));
  };

  const clearFilter = () => {
    setLogs([]); // 清空现有日志
    setFilter({});
    setSearchQuery('');
    setCurrentPage(1); // 重置到第一页
  };

  const refreshLogs = () => {
    loadLogs();
  };

  const goToPage = (page: number) => {
    setLogs([]); // 清空现有日志
    setCurrentPage(page);
    // 滚动到顶部
    window.scrollTo({ top: 0, behavior: 'smooth' });
  };

  const changePageSize = (newPageSize: number) => {
    setLogs([]); // 清空现有日志
    setPageSize(newPageSize);
    setCurrentPage(1); // 重置到第一页
  };

  useEffect(() => {
    setLogs([]); // 清空现有日志
    setCurrentPage(1); // 搜索或过滤时重置到第一页
    // 注意：这里不调用 loadLogs，因为 setCurrentPage 会触发另一个 useEffect
  }, [searchQuery, filter]);

  useEffect(() => {
    loadLogs(); // 分页变化时加载数据
  }, [currentPage, pageSize, loadLogs]);

  // 自动刷新逻辑 - 只有在代理运行时才自动刷新
  useEffect(() => {
    if (!autoRefresh || !proxyRunning) return;
    
    const interval = setInterval(() => {
      loadLogs();
    }, 5000); // 每5秒刷新一次
    
    return () => clearInterval(interval);
  }, [autoRefresh, proxyRunning, loadLogs]);

  return { 
    logs, 
    isLoading, 
    loadLogs, 
    exportLogs, 
    autoRefresh, 
    setAutoRefresh,
    searchQuery,
    setSearchQuery,
    filter,
    updateFilter,
    clearFilter,
    refreshLogs,
    // 分页相关
    currentPage,
    pageSize,
    totalCount,
    goToPage,
    changePageSize,
    totalPages: Math.ceil(totalCount / pageSize)
  };
}

// 日志配置管理
export function useProxyLogConfig() {
  const [logConfig, setLogConfig] = useState<LogDatabaseConfig | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const loadLogConfig = async () => {
    try {
      setIsLoading(true);
      const config = await proxyApi.getLogConfig();
      setLogConfig(config);
    } catch (error) {
      console.error('加载日志配置失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const updateLogConfig = async (config: LogDatabaseConfig) => {
    try {
      setIsLoading(true);
      await proxyApi.updateLogConfig(config);
      setLogConfig(config);
    } catch (error) {
      console.error('更新日志配置失败:', error);
      throw error;
    } finally {
      setIsLoading(false);
    }
  };

  const cleanupOldLogs = async (daysToKeep: number) => {
    try {
      const deletedCount = await proxyApi.cleanupOldLogs(daysToKeep);
      return deletedCount;
    } catch (error) {
      console.error('清理旧日志失败:', error);
      throw error;
    }
  };

  useEffect(() => {
    loadLogConfig();
  }, []);

  return {
    logConfig,
    isLoading,
    loadLogConfig,
    updateLogConfig,
    cleanupOldLogs
  };
}