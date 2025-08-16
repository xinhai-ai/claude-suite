// src/components/ProxyDetails.tsx - 代理服务详情页面

import React, { useState, useEffect } from 'react';
import { 
  ArrowLeft, 
  Play, 
  Square, 
  Settings, 
  Activity, 
  Server, 
  Globe, 
  Clock, 
  CheckCircle, 
  XCircle, 
  AlertCircle,
  TrendingUp,
  BarChart3,
  RefreshCw,
  Plus,
  Trash2,
  Edit,
  Download,
  Filter,
  Target,
  Database,
  FileText,
  Loader2,
  Eye,
  X,
  Zap,
  RotateCcw,
  Code
} from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Switch } from '@/components/ui/switch';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Input } from '@/components/ui/input';
import { Pagination } from '@/components/ui/pagination';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useProxyStatus, useProxyConfig, useProxyStats, useProxyLogs } from '@/hooks/useProxy';
import { proxyApi, proxyUtils } from '@/lib/proxyApi';
import { cn } from '@/lib/utils';
import type { ProxyEndpoint, ProxyLogEntry } from '@/types/proxy';
import ProxyEndpointDialog from './ProxyEndpointDialog';
import ProxySettingsDialog from './ProxySettingsDialog';
import ProxyLogDetailPage from './ProxyLogDetailPage';
import ProxyLogFilterDialog from './ProxyLogFilterDialog';
import ProxyPreLogViewer from './ProxyPreLogViewer';

interface ProxyDetailsProps {
  onBack: () => void;
}

const ProxyDetails: React.FC<ProxyDetailsProps> = ({ onBack }) => {
  const [activeTab, setActiveTab] = useState('overview');
  const [selectedEndpoint, setSelectedEndpoint] = useState<ProxyEndpoint | null>(null);
  const [showAddEndpoint, setShowAddEndpoint] = useState(false);
  const [showEditEndpoint, setShowEditEndpoint] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [claudeSettingsStatus, setClaudeSettingsStatus] = useState<any>(null);
  const [selectedLogEntry, setSelectedLogEntry] = useState<ProxyLogEntry | null>(null);
  const [showLogDetail, setShowLogDetail] = useState(false);
  const [showLogFilter, setShowLogFilter] = useState(false);
  const [deleteEndpointDialogOpen, setDeleteEndpointDialogOpen] = useState(false);
  const [endpointToDelete, setEndpointToDelete] = useState<ProxyEndpoint | null>(null);
  const [isDeletingEndpoint, setIsDeletingEndpoint] = useState(false);

  const { status, isLoading: statusLoading, startProxy, stopProxy } = useProxyStatus();
  const { config, loadConfig, removeEndpoint, updateEndpoint } = useProxyConfig();
  const { usageStats, realtimeStats } = useProxyStats();
  const { 
    logs, 
    isLoading: logsLoading, 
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
    totalPages,
    goToPage,
    changePageSize
  } = useProxyLogs(proxyUtils.isProxyRunning(status));

  // 加载 Claude settings 状态
  const loadClaudeSettingsStatus = async () => {
    try {
      const settingsStatus = await proxyApi.getClaudeSettingsStatus();
      setClaudeSettingsStatus(settingsStatus);
    } catch (error) {
      console.error('加载 Claude settings 状态失败:', error);
    }
  };

  useEffect(() => {
    loadClaudeSettingsStatus();
    // 定期刷新 Claude settings 状态
    const interval = setInterval(loadClaudeSettingsStatus, 5000);
    return () => clearInterval(interval);
  }, []);

  const handleToggleProxy = async () => {
    try {
      if (proxyUtils.isProxyRunning(status)) {
        await stopProxy();
      } else {
        await startProxy();
      }
      // 刷新 Claude settings 状态
      await loadClaudeSettingsStatus();
    } catch (error) {
      console.error('代理服务操作失败:', error);
    }
  };

  const handleEditEndpoint = (endpoint: ProxyEndpoint) => {
    setSelectedEndpoint(endpoint);
    setShowEditEndpoint(true);
  };

  const handleDeleteEndpoint = (endpoint: ProxyEndpoint) => {
    setEndpointToDelete(endpoint);
    setDeleteEndpointDialogOpen(true);
  };

  const confirmDeleteEndpoint = async () => {
    if (!endpointToDelete) return;
    
    setIsDeletingEndpoint(true);
    try {
      await removeEndpoint(endpointToDelete.id);
      setDeleteEndpointDialogOpen(false);
      setEndpointToDelete(null);
      console.log('端点已删除');
    } catch (error) {
      console.error('删除端点失败:', error);
    } finally {
      setIsDeletingEndpoint(false);
    }
  };

  const cancelDeleteEndpoint = () => {
    setDeleteEndpointDialogOpen(false);
    setEndpointToDelete(null);
  };

  const handleToggleEndpoint = async (endpoint: ProxyEndpoint, enabled: boolean) => {
    try {
      const updatedEndpoint = { ...endpoint, enabled };
      await updateEndpoint(updatedEndpoint);
      await loadConfig(); // 重新加载配置以更新UI
      console.log('端点状态已更新:', enabled ? '启用' : '禁用');
    } catch (error) {
      console.error('切换端点状态失败:', error);
    }
  };

  const handleEndpointSaved = async () => {
    // 刷新配置
    console.log('端点已保存，刷新配置');
    try {
      await loadConfig();
      console.log('配置刷新成功');
    } catch (error) {
      console.error('刷新配置失败:', error);
    }
  };

  const handleViewLogDetail = (logEntry: ProxyLogEntry) => {
    setSelectedLogEntry(logEntry);
    setShowLogDetail(true);
  };

  const handleBackFromLogDetail = () => {
    setShowLogDetail(false);
    setSelectedLogEntry(null);
  };

  // 如果显示日志详情，渲染日志详情页面
  if (showLogDetail && selectedLogEntry) {
    return (
      <ProxyLogDetailPage
        logEntry={selectedLogEntry}
        onBack={handleBackFromLogDetail}
      />
    );
  }

  const getEndpointHealthColor = (health: string) => {
    switch (health) {
      case 'healthy': return 'text-green-500';
      case 'degraded': return 'text-yellow-500';
      case 'unhealthy': return 'text-red-500';
      default: return 'text-gray-500';
    }
  };

  const getEndpointHealthIcon = (health: string) => {
    switch (health) {
      case 'healthy': return <CheckCircle className="w-4 h-4" />;
      case 'degraded': return <AlertCircle className="w-4 h-4" />;
      case 'unhealthy': return <XCircle className="w-4 h-4" />;
      default: return <Clock className="w-4 h-4" />;
    }
  };

  return (
    <div className="flex flex-col h-screen max-w-7xl mx-auto p-6">
      {/* Header */}
      <div className="flex items-center justify-between mb-6">
        <div className="flex items-center gap-3">
          <Button variant="ghost" size="sm" onClick={onBack}>
            <ArrowLeft className="h-4 w-4" />
          </Button>
          <div>
            <h2 className="text-2xl font-bold flex items-center gap-2">
              <Globe className="w-6 h-6" />
              本地代理服务
            </h2>
            <p className="text-muted-foreground">管理代理端点、监控统计数据和查看请求日志</p>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <Button
            variant="outline"
            size="sm"
            onClick={() => window.location.reload()}
          >
            <RefreshCw className="w-4 h-4 mr-2" />
            刷新
          </Button>
          
          <Button
            variant={proxyUtils.isProxyRunning(status) ? "secondary" : "default"}
            onClick={handleToggleProxy}
            disabled={statusLoading}
          >
            {statusLoading ? (
              <Loader2 className="w-4 h-4 mr-2 animate-spin" />
            ) : proxyUtils.isProxyRunning(status) ? (
              <Square className="w-4 h-4 mr-2" />
            ) : (
              <Play className="w-4 h-4 mr-2" />
            )}
            {statusLoading ? '处理中...' : proxyUtils.isProxyRunning(status) ? '停止服务' : '启动服务'}
          </Button>

          <Button variant="outline" onClick={() => setShowSettings(true)}>
            <Settings className="w-4 h-4 mr-2" />
            设置
          </Button>
        </div>
      </div>

      {/* Status Overview */}
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4 mb-6">
        <Card>
          <CardContent className="p-4">
            <div className="flex items-center gap-2">
              <div className={cn(
                "w-3 h-3 rounded-full",
                proxyUtils.isProxyRunning(status) ? "bg-green-500 animate-pulse" : "bg-gray-400"
              )} />
              <div>
                <p className="text-sm font-medium">服务状态</p>
                <p className="text-lg font-bold">
                  {proxyUtils.isProxyRunning(status) ? '运行中' : '已停止'}
                </p>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardContent className="p-4">
            <div className="flex items-center gap-2">
              <Activity className="w-4 h-4 text-blue-500" />
              <div>
                <p className="text-sm font-medium">总请求数</p>
                <p className="text-lg font-bold">
                  {realtimeStats?.total_requests.toLocaleString() || '0'}
                </p>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardContent className="p-4">
            <div className="flex items-center gap-2">
              <TrendingUp className="w-4 h-4 text-green-500" />
              <div>
                <p className="text-sm font-medium">成功率</p>
                <p className="text-lg font-bold">
                  {realtimeStats?.success_rate_last_hour.toFixed(1) || '0.0'}%
                </p>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardContent className="p-4">
            <div className="flex items-center gap-2">
              <Clock className="w-4 h-4 text-orange-500" />
              <div>
                <p className="text-sm font-medium">平均响应</p>
                <p className="text-lg font-bold">
                  {realtimeStats?.average_response_time_last_hour.toFixed(0) || '0'}ms
                </p>
              </div>
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Main Content Tabs */}
      <Tabs value={activeTab} onValueChange={setActiveTab} className="flex-1 flex flex-col">
        <TabsList className="grid w-full grid-cols-5 mb-4">
          <TabsTrigger value="overview" className="flex items-center gap-2">
            <BarChart3 className="w-4 h-4" />
            概览
          </TabsTrigger>
          <TabsTrigger value="realtime" className="flex items-center gap-2">
            <Zap className="w-4 h-4" />
            实时状态
          </TabsTrigger>
          <TabsTrigger value="endpoints" className="flex items-center gap-2">
            <Target className="w-4 h-4" />
            端点管理
          </TabsTrigger>
          <TabsTrigger value="logs" className="flex items-center gap-2">
            <FileText className="w-4 h-4" />
            请求日志
          </TabsTrigger>
          <TabsTrigger value="stats" className="flex items-center gap-2">
            <Database className="w-4 h-4" />
            统计分析
          </TabsTrigger>
        </TabsList>

        {/* Overview Tab */}
        <TabsContent value="overview" className="flex-1">
          <div className="h-full overflow-y-auto">
            <div className="space-y-6">
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
                {/* Real-time Metrics */}
                <Card>
                  <CardHeader>
                    <CardTitle className="flex items-center gap-2">
                      <Activity className="w-5 h-5" />
                      实时指标
                    </CardTitle>
                  </CardHeader>
                  <CardContent className="space-y-4">
                    {realtimeStats ? (
                      <>
                        <div className="flex justify-between items-center">
                          <span className="text-sm">每分钟请求数</span>
                          <span className="font-mono">{realtimeStats.current_requests_per_minute.toFixed(1)}</span>
                        </div>
                        <div className="flex justify-between items-center">
                          <span className="text-sm">每分钟Token数</span>
                          <span className="font-mono">{proxyUtils.formatTokens(realtimeStats.tokens_per_minute)}</span>
                        </div>
                        <div className="flex justify-between items-center">
                          <span className="text-sm">预估小时成本</span>
                          <span className="font-mono">${realtimeStats.estimated_hourly_cost.toFixed(4)}</span>
                        </div>
                        <div className="flex justify-between items-center">
                          <span className="text-sm">运行时间</span>
                          <span className="font-mono">{proxyUtils.formatUptime(realtimeStats.uptime_seconds)}</span>
                        </div>
                      </>
                    ) : (
                      <div className="text-center text-muted-foreground py-8">
                        <Activity className="w-8 h-8 mx-auto mb-2 opacity-50" />
                        <p>服务未运行</p>
                      </div>
                    )}
                  </CardContent>
                </Card>

                {/* Claude Settings Status */}
                <Card>
                  <CardHeader>
                    <CardTitle className="flex items-center gap-2">
                      <Settings className="w-5 h-5" />
                      Claude Settings 状态
                    </CardTitle>
                  </CardHeader>
                  <CardContent className="space-y-4">
                    {claudeSettingsStatus ? (
                      <>
                        <div className="space-y-3">
                          <div>
                            <div className="flex justify-between items-center mb-1">
                              <span className="text-sm font-medium">ANTHROPIC_BASE_URL</span>
                              <Badge variant={claudeSettingsStatus.current.ANTHROPIC_BASE_URL ? "default" : "secondary"}>
                                {claudeSettingsStatus.current.ANTHROPIC_BASE_URL ? "已设置" : "未设置"}
                              </Badge>
                            </div>
                            <p className="text-xs text-muted-foreground font-mono">
                              {claudeSettingsStatus.current.ANTHROPIC_BASE_URL || "未设置"}
                            </p>
                          </div>
                          
                          <div>
                            <div className="flex justify-between items-center mb-1">
                              <span className="text-sm font-medium">ANTHROPIC_AUTH_TOKEN</span>
                              <Badge variant={claudeSettingsStatus.current.ANTHROPIC_AUTH_TOKEN ? "default" : "secondary"}>
                                {claudeSettingsStatus.current.ANTHROPIC_AUTH_TOKEN ? "已设置" : "未设置"}
                              </Badge>
                            </div>
                            <p className="text-xs text-muted-foreground font-mono">
                              {claudeSettingsStatus.current.ANTHROPIC_AUTH_TOKEN || "未设置"}
                            </p>
                          </div>
                        </div>
                        
                        {claudeSettingsStatus.has_backup && (
                          <div className="mt-4 p-3 bg-blue-50 dark:bg-blue-950/30 rounded-lg">
                            <div className="flex items-center gap-2 mb-2">
                              <CheckCircle className="w-4 h-4 text-blue-500" />
                              <span className="text-sm font-medium text-blue-700 dark:text-blue-300">
                                Claude Settings 已备份
                              </span>
                            </div>
                            <p className="text-xs text-blue-600 dark:text-blue-400">
                              备份时间: {new Date(claudeSettingsStatus.backup?.backup_timestamp).toLocaleString()}
                            </p>
                          </div>
                        )}
                        
                        <div className="text-xs text-muted-foreground">
                          <p>• 启动代理服务时自动在 env 中设置 ANTHROPIC_BASE_URL 为代理地址</p>
                          <p>• 启动代理服务时自动在 env 中设置 ANTHROPIC_AUTH_TOKEN 为端点Token</p>
                          <p>• 停止代理服务时自动恢复原始的 env 设置</p>
                          <p>• 配置文件位置: ~/.claude/settings.json (env 对象下)</p>
                        </div>
                      </>
                    ) : (
                      <div className="text-center text-muted-foreground py-8">
                        <Settings className="w-8 h-8 mx-auto mb-2 opacity-50" />
                        <p>加载 Claude Settings 状态...</p>
                      </div>
                    )}
                  </CardContent>
                </Card>
              </div>

              {/* Active Endpoints */}
              <Card>
                <CardHeader>
                  <CardTitle className="flex items-center gap-2">
                    <Server className="w-5 h-5" />
                    端点健康状态
                  </CardTitle>
                </CardHeader>
                <CardContent>
                  {config?.endpoints && config.endpoints.length > 0 ? (
                    <div className="space-y-3">
                      {config.endpoints.filter(ep => ep.enabled).map((endpoint) => (
                        <div key={endpoint.id} className="flex items-center justify-between p-3 border rounded-lg">
                          <div className="flex items-center gap-3">
                            <div className={cn(
                              "flex items-center gap-1",
                              getEndpointHealthColor(realtimeStats?.endpoint_health[endpoint.id] || 'unknown')
                            )}>
                              {getEndpointHealthIcon(realtimeStats?.endpoint_health[endpoint.id] || 'unknown')}
                            </div>
                            <div>
                              <p className="font-medium">{endpoint.name}</p>
                              <p className="text-xs text-muted-foreground">{endpoint.url}</p>
                            </div>
                          </div>
                          <Badge variant="outline">
                            优先级 {endpoint.priority}
                          </Badge>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="text-center text-muted-foreground py-8">
                      <Server className="w-8 h-8 mx-auto mb-2 opacity-50" />
                      <p>暂无配置的端点</p>
                    </div>
                  )}
                </CardContent>
              </Card>
            </div>
          </div>
        </TabsContent>

        {/* Realtime Status Tab */}
        <TabsContent value="realtime" className="flex-1">
          <div className="h-full overflow-y-auto">
            <ProxyPreLogViewer />
          </div>
        </TabsContent>

        {/* Endpoints Tab */}
        <TabsContent value="endpoints" className="flex-1">
          <div className="h-full overflow-y-auto">
            <div className="space-y-6">
              <div className="flex justify-between items-center">
                <h3 className="text-lg font-semibold">端点配置</h3>
                <Button onClick={() => setShowAddEndpoint(true)}>
                  <Plus className="w-4 h-4 mr-2" />
                  添加端点
                </Button>
              </div>

              {config?.endpoints && config.endpoints.length > 0 ? (
                <div className="grid gap-4">
                  {config.endpoints.map((endpoint) => (
                    <Card key={endpoint.id}>
                      <CardContent className="p-4">
                        <div className="flex items-center justify-between">
                          <div className="flex items-center gap-4">
                            <div className="flex items-center gap-2">
                              <div className={cn(
                                "w-3 h-3 rounded-full",
                                endpoint.enabled ? "bg-green-500" : "bg-gray-400"
                              )} />
                              <div>
                                <h4 className="font-medium">{endpoint.name}</h4>
                                <p className="text-sm text-muted-foreground">{endpoint.url}</p>
                              </div>
                            </div>
                            <div className="flex gap-2">
                              <Badge variant="outline">优先级 {endpoint.priority}</Badge>
                              <Badge variant="outline">权重 {endpoint.weight}</Badge>
                              <Badge variant="outline">超时 {endpoint.timeout_ms}ms</Badge>
                              {endpoint.enabled ? (
                                <Badge variant="default" className="bg-green-100 text-green-800">已启用</Badge>
                              ) : (
                                <Badge variant="secondary" className="bg-gray-100 text-gray-600">已禁用</Badge>
                              )}
                            </div>
                          </div>
                          <div className="flex items-center gap-3">
                            <div className="flex items-center gap-2">
                              <Switch
                                checked={endpoint.enabled}
                                onCheckedChange={(checked) => handleToggleEndpoint(endpoint, checked)}
                              />
                              <span className="text-sm text-muted-foreground">
                                {endpoint.enabled ? '启用' : '禁用'}
                              </span>
                            </div>
                            <div className="flex gap-2">
                              <Button variant="outline" size="sm" onClick={() => handleEditEndpoint(endpoint)}>
                                <Edit className="w-4 h-4" />
                              </Button>
                              <Button variant="outline" size="sm" onClick={() => handleDeleteEndpoint(endpoint)}>
                                <Trash2 className="w-4 h-4" />
                              </Button>
                            </div>
                          </div>
                        </div>
                      </CardContent>
                    </Card>
                  ))}
                </div>
              ) : (
                <Card>
                  <CardContent className="text-center py-12">
                    <Target className="w-12 h-12 text-muted-foreground mx-auto mb-4" />
                    <h3 className="text-lg font-semibold mb-2">暂无端点配置</h3>
                    <p className="text-muted-foreground mb-4">
                      添加您的第一个API端点以开始使用代理服务
                    </p>
                    <Button onClick={() => setShowAddEndpoint(true)}>
                      <Plus className="w-4 h-4 mr-2" />
                      添加端点
                    </Button>
                  </CardContent>
                </Card>
              )}
            </div>
          </div>
        </TabsContent>

        {/* Logs Tab */}
        <TabsContent value="logs" className="flex-1">
          <div className="h-full overflow-y-auto">
            <div className="space-y-6">
              <div className="flex justify-between items-center">
                <div className="flex items-center gap-3">
                  <h3 className="text-lg font-semibold">请求日志</h3>
                  {logs.length > 0 && (
                    <Badge variant="secondary" className="text-xs">
                      {logs.length} 条记录
                    </Badge>
                  )}
                  {Object.keys(filter).length > 0 && (
                    <Badge variant="outline" className="text-xs">
                      <Filter className="w-3 h-3 mr-1" />
                      已筛选
                    </Badge>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  {/* 搜索框 */}
                  <div className="relative min-w-[200px]">
                    <Input
                      placeholder="搜索日志内容..."
                      value={searchQuery}
                      onChange={(e) => setSearchQuery(e.target.value)}
                      className="pr-8"
                    />
                    {searchQuery && (
                      <Button
                        variant="ghost"
                        size="sm"
                        className="absolute right-1 top-1/2 transform -translate-y-1/2 h-6 w-6 p-0"
                        onClick={() => setSearchQuery('')}
                      >
                        <X className="h-3 w-3" />
                      </Button>
                    )}
                  </div>
                  
                  {/* 自动刷新开关 */}
                  <div className="flex items-center gap-2 px-3 py-2 border rounded-lg">
                    <Switch
                      checked={autoRefresh}
                      onCheckedChange={setAutoRefresh}
                      disabled={!proxyUtils.isProxyRunning(status)}
                    />
                    <span className="text-sm whitespace-nowrap">
                      自动刷新
                    </span>
                  </div>

                  {/* 手动刷新按钮 */}
                  <Button 
                    variant="outline" 
                    size="sm"
                    onClick={refreshLogs}
                    disabled={logsLoading}
                  >
                    {logsLoading ? (
                      <Loader2 className="w-4 h-4 mr-2 animate-spin" />
                    ) : (
                      <RefreshCw className="w-4 h-4 mr-2" />
                    )}
                    刷新
                  </Button>

                  {/* 过滤器按钮 */}
                  <Button 
                    variant="outline" 
                    size="sm"
                    onClick={() => setShowLogFilter(true)}
                  >
                    <Filter className="w-4 h-4 mr-2" />
                    筛选
                  </Button>

                  {/* 导出按钮 */}
                  <Button variant="outline" size="sm">
                    <Download className="w-4 h-4 mr-2" />
                    导出
                  </Button>

                  {/* 清除过滤器 */}
                  {(Object.keys(filter).length > 0 || searchQuery) && (
                    <Button 
                      variant="ghost" 
                      size="sm"
                      onClick={clearFilter}
                      className="text-muted-foreground"
                    >
                      <X className="w-4 h-4 mr-2" />
                      清除
                    </Button>
                  )}
                </div>
              </div>

          {/* 过滤器指示器 */}
          {Object.keys(filter).length > 0 && (
            <div className="flex flex-wrap gap-2">
              {filter.endpoint_id && (
                <Badge variant="secondary" className="text-xs">
                  端点: {config?.endpoints.find(e => e.id === filter.endpoint_id)?.name || filter.endpoint_id}
                  <button 
                    onClick={() => updateFilter({ endpoint_id: undefined })}
                    className="ml-1 hover:bg-destructive/20 rounded-full"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </Badge>
              )}
              {filter.method && (
                <Badge variant="secondary" className="text-xs">
                  方法: {filter.method}
                  <button 
                    onClick={() => updateFilter({ method: undefined })}
                    className="ml-1 hover:bg-destructive/20 rounded-full"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </Badge>
              )}
              {filter.status_code && (
                <Badge variant="secondary" className="text-xs">
                  状态码: {filter.status_code}
                  <button 
                    onClick={() => updateFilter({ status_code: undefined })}
                    className="ml-1 hover:bg-destructive/20 rounded-full"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </Badge>
              )}
              {filter.time_range && (
                <Badge variant="secondary" className="text-xs">
                  时间: {filter.time_range}
                  <button 
                    onClick={() => updateFilter({ time_range: undefined })}
                    className="ml-1 hover:bg-destructive/20 rounded-full"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </Badge>
              )}
              {filter.exclude_model && (
                <Badge variant="secondary" className="text-xs">
                  排除模型: {filter.exclude_model}
                  <button 
                    onClick={() => updateFilter({ exclude_model: undefined })}
                    className="ml-1 hover:bg-destructive/20 rounded-full"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </Badge>
              )}
            </div>
          )}

          {logs && logs.length > 0 ? (
            <div>
              {/* 日志列表 - 卡片布局 */}
              <div className="space-y-4">
                {logs.map((log) => (
                  <Card 
                    key={log.request_id}
                    className="cursor-pointer hover:shadow-md transition-all duration-200"
                    onClick={() => handleViewLogDetail(log)}
                  >
                    <CardContent className="p-6">
                      {/* 第一行：时间、端点、状态 */}
                      <div className="flex items-center justify-between mb-4">
                        <div className="flex items-center gap-4">
                          {/* 时间 */}
                          <div className="flex items-center gap-2">
                            <Clock className="w-4 h-4 text-muted-foreground" />
                            <div className="text-sm">
                              <div className="font-mono">
                                {new Date(log.timestamp).toLocaleDateString()} {new Date(log.timestamp).toLocaleTimeString()}
                              </div>
                            </div>
                          </div>

                          {/* 端点信息 */}
                          <div className="flex items-center gap-2">
                            <Badge variant="outline" className="font-medium">
                              {log.endpoint_name}
                            </Badge>
                            <Badge variant="secondary" className="text-xs">
                              {log.method}
                            </Badge>
                          </div>

                          {/* 特殊标记 */}
                          <div className="flex items-center gap-2">
                            {log.attempt_count && log.attempt_count > 1 && (
                              <Badge variant="secondary" className="text-xs">
                                <RotateCcw className="w-3 h-3 mr-1" />
                                {log.attempt_count}次重试
                              </Badge>
                            )}
                            {log.is_stream && (
                              <Badge variant="outline" className="text-xs">
                                <Zap className="w-3 h-3 mr-1" />
                                流式
                              </Badge>
                            )}
                          </div>
                        </div>

                        {/* 状态和操作 */}
                        <div className="flex items-center gap-3">
                          <div className="flex items-center gap-2">
                            {log.status_code >= 200 && log.status_code < 300 ? (
                              <CheckCircle className="w-4 h-4 text-green-500" />
                            ) : log.status_code >= 400 ? (
                              <XCircle className="w-4 h-4 text-red-500" />
                            ) : (
                              <AlertCircle className="w-4 h-4 text-yellow-500" />
                            )}
                            <Badge 
                              variant={log.status_code >= 200 && log.status_code < 400 ? "default" : "destructive"}
                              className="text-sm font-mono"
                            >
                              {log.status_code}
                            </Badge>
                          </div>
                          <Eye className="w-4 h-4 text-muted-foreground" />
                        </div>
                      </div>

                      {/* 第二行：路径和模型 */}
                      <div className="flex items-center justify-between mb-4">
                        <div className="flex items-center gap-2 flex-1 min-w-0">
                          <span className="text-sm text-muted-foreground font-mono bg-muted px-2 py-1 rounded truncate">
                            {log.path}
                          </span>
                          {log.model && (
                            <Badge variant="outline" className="text-xs">
                              <Code className="w-3 h-3 mr-1" />
                              {log.model}
                            </Badge>
                          )}
                        </div>
                        
                        <div className="flex items-center gap-4 text-sm">
                          {/* 耗时 */}
                          <div className="flex items-center gap-1">
                            <Clock className="w-3 h-3 text-muted-foreground" />
                            <span className="font-mono">{log.duration_ms}ms</span>
                          </div>
                        </div>
                      </div>

                      {/* 第三行：Token统计 */}
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-6 text-sm">
                          <div className="flex items-center gap-2">
                            <span className="text-muted-foreground">输入Token:</span>
                            <span className="text-blue-600 font-mono font-medium">
                              {(log.input_tokens || 0).toLocaleString()}
                            </span>
                          </div>
                          <div className="flex items-center gap-2">
                            <span className="text-muted-foreground">输出Token:</span>
                            <span className="text-green-600 font-mono font-medium">
                              {(log.output_tokens || 0).toLocaleString()}
                            </span>
                          </div>
                          {(log.cache_creation_input_tokens || log.cache_read_input_tokens) && (
                            <div className="flex items-center gap-4">
                              {log.cache_creation_input_tokens && (
                                <div className="flex items-center gap-1">
                                  <span className="text-muted-foreground text-xs">缓存创建:</span>
                                  <span className="text-orange-600 font-mono font-medium text-xs">
                                    {log.cache_creation_input_tokens.toLocaleString()}
                                  </span>
                                </div>
                              )}
                              {log.cache_read_input_tokens && (
                                <div className="flex items-center gap-1">
                                  <span className="text-muted-foreground text-xs">缓存读取:</span>
                                  <span className="text-cyan-600 font-mono font-medium text-xs">
                                    {log.cache_read_input_tokens.toLocaleString()}
                                  </span>
                                </div>
                              )}
                            </div>
                          )}
                          <div className="flex items-center gap-2">
                            <span className="text-muted-foreground">总Token:</span>
                            <span className="text-purple-600 font-mono font-medium">
                              {((log.input_tokens || 0) + (log.output_tokens || 0) + (log.cache_creation_input_tokens || 0) + (log.cache_read_input_tokens || 0)).toLocaleString()}
                            </span>
                          </div>
                        </div>

                        {/* 错误指示器 */}
                        {log.error_message && (
                          <div className="flex items-center gap-2">
                            <AlertCircle className="w-4 h-4 text-destructive" />
                            <span className="text-xs text-destructive">有错误</span>
                          </div>
                        )}
                      </div>
                    </CardContent>
                  </Card>
                ))}
              </div>

              {/* 分页组件 */}
              <Pagination
                currentPage={currentPage}
                totalPages={totalPages}
                pageSize={pageSize}
                totalCount={totalCount}
                onPageChange={goToPage}
                onPageSizeChange={changePageSize}
                pageSizeOptions={[10, 30, 50, 100]}
                showSizeChanger={true}
              />
            </div>
          ) : (
            <Card>
              <CardContent className="text-center py-12">
                {logsLoading ? (
                  <div className="flex flex-col items-center gap-4">
                    <Loader2 className="w-8 h-8 text-muted-foreground animate-spin" />
                    <p className="text-muted-foreground">加载日志中...</p>
                  </div>
                ) : searchQuery || Object.keys(filter).length > 0 ? (
                  <div className="flex flex-col items-center gap-4">
                    <Filter className="w-12 h-12 text-muted-foreground opacity-50" />
                    <div>
                      <h3 className="text-lg font-semibold mb-2">未找到匹配的日志</h3>
                      <p className="text-muted-foreground mb-4">
                        尝试调整搜索条件或清除过滤器
                      </p>
                      <Button variant="outline" onClick={clearFilter}>
                        <X className="w-4 h-4 mr-2" />
                        清除搜索和过滤器
                      </Button>
                    </div>
                  </div>
                ) : (
                  <>
                    <FileText className="w-12 h-12 text-muted-foreground mx-auto mb-4 opacity-50" />
                    <h3 className="text-lg font-semibold mb-2">暂无请求日志</h3>
                    <p className="text-muted-foreground mb-2">
                      启动代理服务后，请求日志将显示在这里
                    </p>
                    <p className="text-sm text-muted-foreground">
                      💡 点击日志行可查看完整的请求详情
                    </p>
                  </>
                )}
              </CardContent>
            </Card>
          )}
            </div>
          </div>
        </TabsContent>

        {/* Stats Tab */}
        <TabsContent value="stats" className="flex-1">
          <div className="w-full">
            <div className="space-y-6">
              <h3 className="text-lg font-semibold">统计分析</h3>
              
              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="text-base">总体统计</CardTitle>
              </CardHeader>
              <CardContent className="space-y-2">
                <div className="flex justify-between">
                  <span className="text-sm">总请求数</span>
                  <span className="font-mono">{usageStats?.total_requests.toLocaleString() || '0'}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-sm">成功请求</span>
                  <span className="font-mono">{usageStats?.successful_requests.toLocaleString() || '0'}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-sm">失败请求</span>
                  <span className="font-mono">{usageStats?.failed_requests.toLocaleString() || '0'}</span>
                </div>
              </CardContent>
            </Card>

            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="text-base">Token使用</CardTitle>
              </CardHeader>
              <CardContent className="space-y-2">
                <div className="flex justify-between">
                  <span className="text-sm">输入Token</span>
                  <span className="font-mono">{proxyUtils.formatTokens(usageStats?.total_input_tokens || 0)}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-sm">输出Token</span>
                  <span className="font-mono">{proxyUtils.formatTokens(usageStats?.total_output_tokens || 0)}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-sm">预估成本</span>
                  <span className="font-mono">${(usageStats?.estimated_cost || 0).toFixed(4)}</span>
                </div>
              </CardContent>
            </Card>

            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="text-base">性能指标</CardTitle>
              </CardHeader>
              <CardContent className="space-y-2">
                <div className="flex justify-between">
                  <span className="text-sm">平均响应时间</span>
                  <span className="font-mono">{(usageStats?.average_response_time || 0).toFixed(0)}ms</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-sm">时间范围</span>
                  <span className="font-mono">{usageStats?.time_range || '24h'}</span>
                </div>
              </CardContent>
            </Card>
              </div>
            </div>
          </div>
        </TabsContent>
      </Tabs>

      {/* Add Endpoint Dialog */}
      <ProxyEndpointDialog
        open={showAddEndpoint}
        onOpenChange={setShowAddEndpoint}
        onEndpointSaved={handleEndpointSaved}
      />

      {/* Edit Endpoint Dialog */}
      <ProxyEndpointDialog
        open={showEditEndpoint}
        onOpenChange={(open) => {
          setShowEditEndpoint(open);
          if (!open) setSelectedEndpoint(null);
        }}
        endpoint={selectedEndpoint}
        onEndpointSaved={handleEndpointSaved}
      />

      {/* Settings Dialog */}
      <ProxySettingsDialog
        open={showSettings}
        onOpenChange={setShowSettings}
        onSettingsSaved={() => {
          setShowSettings(false);
          // Optionally refresh config or show success message
        }}
      />

      {/* Log Filter Dialog */}
      <ProxyLogFilterDialog
        open={showLogFilter}
        onOpenChange={setShowLogFilter}
        filter={filter}
        onFilterChange={updateFilter}
        onClearFilter={clearFilter}
        config={config || undefined}
      />

      {/* Delete Endpoint Confirmation Dialog */}
      <Dialog open={deleteEndpointDialogOpen} onOpenChange={(open) => {
        if (!open) {
          cancelDeleteEndpoint();
        }
      }}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>确认删除端点</DialogTitle>
            <DialogDescription>
              您确定要删除端点 "{endpointToDelete?.name || ""}" 吗？
              此操作无法撤销，删除后所有使用此端点的请求将会失败。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              variant="outline"
              onClick={cancelDeleteEndpoint}
              disabled={isDeletingEndpoint}
            >
              取消
            </Button>
            <Button
              variant="destructive"
              onClick={confirmDeleteEndpoint}
              disabled={isDeletingEndpoint}
            >
              {isDeletingEndpoint ? "删除中..." : "确认删除"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

    </div>
  );
};

export default ProxyDetails;