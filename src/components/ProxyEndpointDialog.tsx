// src/components/ProxyEndpointDialog.tsx - 融合版代理端点配置对话框

import React, { useState, useEffect } from 'react';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { useProxyConfig } from '@/hooks/useProxy';
import { proxyApi } from '@/lib/proxyApi';
import { invoke } from '@tauri-apps/api/core';
import type { ProxyEndpoint } from '@/types/proxy';
import { Loader2, Plus, TestTube, Target, Settings, Import, Link, Zap, Database, Key, RefreshCw } from 'lucide-react';

// 中转站相关类型定义
interface RelayStation {
  id: string;
  name: string;
  description?: string;
  api_url: string;
  adapter: 'newapi' | 'oneapi' | 'yourapi' | 'custom';
  enabled: boolean;
  system_token: string;
}

interface RelayStationToken {
  id: string;
  station_id: string;
  name: string;
  token: string;
  enabled: boolean;
}

interface ApiEndpoint {
  url: string;
  route: string;
  description: string;
  color: string;
  model?: string;
}

interface ProxyEndpointDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  endpoint?: ProxyEndpoint | null;
  onEndpointSaved?: () => void;
}

const ProxyEndpointDialog: React.FC<ProxyEndpointDialogProps> = ({
  open,
  onOpenChange,
  endpoint,
  onEndpointSaved
}) => {
  const { addEndpoint, updateEndpoint } = useProxyConfig();
  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ success: boolean; message: string } | null>(null);

  // 中转站相关状态
  const [relayStations, setRelayStations] = useState<RelayStation[]>([]);
  const [selectedStation, setSelectedStation] = useState<string>('');
  const [stationTokens, setStationTokens] = useState<RelayStationToken[]>([]);
  const [selectedToken, setSelectedToken] = useState<string>('');
  const [loadingStations, setLoadingStations] = useState(false);
  const [loadingTokens, setLoadingTokens] = useState(false);

  // API端点相关状态
  const [apiEndpoints, setApiEndpoints] = useState<ApiEndpoint[]>([]);
  const [loadingEndpoints, setLoadingEndpoints] = useState(false);
  const [selectedApiEndpoint, setSelectedApiEndpoint] = useState<string>('');
  const [customEndpoint, setCustomEndpoint] = useState<string>('');

  // 配置模式：manual（手动配置）、relay（从中转站）
  const [configMode, setConfigMode] = useState<'manual' | 'relay'>('manual');

  // 端点配置表单数据
  const [formData, setFormData] = useState({
    name: '',
    url: '',
    path: '', // 默认为空，可选
    model: '', // 默认为空，可选
    priority: 1,
    weight: 100,
    timeout_ms: 30000,
    enabled: true,
    auth_type: 'api_key' as 'api_key' | 'bearer_token' | 'custom_header',
    header_name: 'x-api-key',
    token: ''
  });

  // 加载中转站列表
  const loadRelayStations = async () => {
    try {
      setLoadingStations(true);
      const stations = await invoke<RelayStation[]>('list_relay_stations');
      setRelayStations(stations.filter(s => s.enabled));
    } catch (error) {
      console.error('加载中转站列表失败:', error);
    } finally {
      setLoadingStations(false);
    }
  };

  // 加载指定中转站的token列表
  const loadStationTokens = async (stationId: string) => {
    try {
      setLoadingTokens(true);
      const response = await invoke<{items: RelayStationToken[]}>('list_station_tokens', {
        stationId,
        page: 1,
        size: 100
      });
      setStationTokens(response.items.filter(t => t.enabled));
    } catch (error) {
      console.error('加载Token列表失败:', error);
      setStationTokens([]);
    } finally {
      setLoadingTokens(false);
    }
  };

  // 加载API端点配置
  const loadApiEndpoints = async () => {
    if (!selectedStation) return;
    
    try {
      setLoadingEndpoints(true);
      // 调用后端API获取中转站的API端点配置
      const endpoints = await invoke<any[]>('load_station_api_endpoints', {
        stationId: selectedStation
      });
      
      // 转换为ApiEndpoint格式
      const formattedEndpoints: ApiEndpoint[] = endpoints.map((ep, index) => ({
        url: ep.url,
        route: ep.route || `端点${index + 1}`,
        description: ep.description || '自定义端点',
        color: ['blue', 'green', 'yellow', 'purple', 'pink'][index % 5],
        model: ep.model
      }));
      
      setApiEndpoints(formattedEndpoints);
      console.log('已加载API端点配置:', formattedEndpoints);
    } catch (error) {
      console.error('加载API端点配置失败:', error);
      setApiEndpoints([]);
    } finally {
      setLoadingEndpoints(false);
    }
  };

  // 处理端点选择变化
  const handleEndpointChange = (value: string) => {
    setSelectedApiEndpoint(value);
    
    const selectedStationInfo = relayStations.find(s => s.id === selectedStation);
    if (!selectedStationInfo) return;

    if (value === 'custom') {
      // 选择自定义端点，使用customEndpoint的值
      setFormData(prev => ({
        ...prev,
        url: customEndpoint || selectedStationInfo.api_url
      }));
    } else if (value === selectedStationInfo.api_url) {
      // 选择默认端点
      setFormData(prev => ({
        ...prev,
        url: selectedStationInfo.api_url,
        path: '',
        model: ''
      }));
    } else {
      // 选择具体的API端点
      const endpoint = apiEndpoints.find(ep => ep.url === value);
      if (endpoint) {
        // 提取路径部分
        let extractedPath = '';
        try {
          const baseUrl = new URL(selectedStationInfo.api_url);
          const endpointUrl = new URL(endpoint.url);
          if (endpointUrl.pathname !== baseUrl.pathname) {
            extractedPath = endpointUrl.pathname;
          }
        } catch (e) {
          console.warn('URL解析失败');
        }

        setFormData(prev => ({
          ...prev,
          url: endpoint.url,
          path: extractedPath,
          model: endpoint.model || prev.model
        }));
      }
    }
  };

  // 从中转站加载配置
  const loadRelayStationConfig = () => {
    const selectedStationInfo = relayStations.find(s => s.id === selectedStation);
    const selectedTokenInfo = stationTokens.find(t => t.id === selectedToken);
    
    if (!selectedStationInfo) return;

    // 构建完整URL - 只有在用户设置了path时才添加
    const baseUrl = selectedStationInfo.api_url.replace(/\/$/, ''); // 移除末尾斜杠
    const pathToUse = formData.path.trim(); // 使用当前表单中的path
    const fullUrl = pathToUse ? `${baseUrl}${pathToUse}` : baseUrl;

    // 确定要使用的token
    let tokenToUse = '';
    if (selectedStationInfo.adapter === 'custom') {
      // 自定义中转站使用system_token
      tokenToUse = selectedStationInfo.system_token || '';
    } else {
      // 其他类型的中转站使用选中的token
      tokenToUse = selectedTokenInfo?.token || '';
    }

    setFormData(prev => {
      const updates: any = {
        url: fullUrl,
        token: tokenToUse
      };
      
      // 只有在name为空时才设置默认名称
      if (!prev.name.trim()) {
        if (selectedStationInfo.adapter === 'custom') {
          updates.name = `${selectedStationInfo.name}-系统配置`;
        } else {
          updates.name = `${selectedStationInfo.name}-${selectedTokenInfo?.name || '系统Token'}`;
        }
      }
      
      return {
        ...prev,
        ...updates
      };
    });
  };

  // 当选择的中转站改变时
  useEffect(() => {
    if (selectedStation && configMode === 'relay') {
      const selectedStationInfo = relayStations.find(s => s.id === selectedStation);
      if (selectedStationInfo?.adapter !== 'custom') {
        loadStationTokens(selectedStation);
      } else {
        setStationTokens([]);
        setSelectedToken('');
        // 对于custom类型，直接使用系统配置
        loadRelayStationConfig();
      }
      
      // 自动设置默认端点
      if (selectedStationInfo) {
        setSelectedApiEndpoint(selectedStationInfo.api_url);
        loadApiEndpoints(); // 自动加载可用的API端点
      }
    } else {
      setStationTokens([]);
      setSelectedToken('');
      setApiEndpoints([]);
      setSelectedApiEndpoint('');
      setCustomEndpoint('');
    }
  }, [selectedStation, configMode]);

  // 当token或路径改变时更新完整配置
  useEffect(() => {
    if (configMode === 'relay' && selectedStation && (selectedToken || stationTokens.length === 0)) {
      loadRelayStationConfig();
    }
  }, [selectedToken, formData.path, configMode, selectedStation, stationTokens]);

  // 当打开对话框时，初始化状态
  useEffect(() => {
    if (open) {
      loadRelayStations();
      
      if (endpoint) {
        // 编辑模式 - 从现有端点提取路径
        let extractedPath = '';
        try {
          const url = new URL(endpoint.url);
          extractedPath = url.pathname;
        } catch {
          // 如果URL解析失败，保持为空
        }

        setFormData({
          name: endpoint.name,
          url: endpoint.url,
          path: extractedPath,
          model: '', // 模型信息无法从现有配置中提取，保持为空
          priority: endpoint.priority,
          weight: endpoint.weight,
          timeout_ms: endpoint.timeout_ms,
          enabled: endpoint.enabled,
          auth_type: (endpoint.auth_config?.auth_type as 'api_key' | 'bearer_token' | 'custom_header') || 'api_key',
          header_name: endpoint.auth_config?.header_name || 'x-api-key',
          token: endpoint.auth_config?.token || endpoint.api_key || '' // 优先使用auth_config，fallback到api_key
        });
        
        // 如果有关联的中转站，设置为中转站模式
        if (endpoint.auth_config?.relay_station_id) {
          setConfigMode('relay');
          setSelectedStation(endpoint.auth_config.relay_station_id);
          if (endpoint.auth_config.relay_station_token_id) {
            setSelectedToken(endpoint.auth_config.relay_station_token_id);
          }
        } else {
          setConfigMode('manual');
        }
      } else {
        // 新建模式
        resetForm();
        setConfigMode('manual');
      }
    }
  }, [open, endpoint]);

  const handleSave = async () => {
    try {
      setSaving(true);
      
      const endpointData: ProxyEndpoint = {
        id: endpoint?.id || crypto.randomUUID(),
        name: formData.name,
        url: formData.url,
        api_key: '', // 保持向后兼容，现在使用auth_config代替
        priority: formData.priority,
        weight: formData.weight,
        timeout_ms: formData.timeout_ms,
        enabled: formData.enabled,
        auth_config: {
          auth_type: formData.auth_type,
          header_name: formData.auth_type === 'custom_header' ? formData.header_name : undefined,
          token: formData.token,
          // 如果是从中转站导入，记录关联信息
          relay_station_id: configMode === 'relay' ? selectedStation : undefined,
          relay_station_token_id: configMode === 'relay' ? selectedToken : undefined,
          // 标识是否来自自定义中转站（不需要添加sk-前缀）
          is_custom_relay_token: configMode === 'relay' && selectedStation ? 
            relayStations.find(s => s.id === selectedStation)?.adapter === 'custom' : false
        }
      };

      console.log('Saving endpoint data:', endpointData);

      if (endpoint) {
        await updateEndpoint(endpointData);
        console.log('Endpoint updated successfully');
      } else {
        await addEndpoint(endpointData);
        console.log('Endpoint added successfully');
      }

      onEndpointSaved?.();
      onOpenChange(false);
      resetForm();
    } catch (error) {
      console.error('保存端点失败:', error);
      alert(`保存端点失败: ${error instanceof Error ? error.message : String(error)}`);
    } finally {
      setSaving(false);
    }
  };

  const handleTestConnection = async () => {
    try {
      setTesting(true);
      setTestResult(null);
      
      const testEndpoint: ProxyEndpoint = {
        id: 'test',
        name: formData.name,
        url: formData.url,
        api_key: '', // 保持向后兼容，现在使用auth_config代替
        priority: formData.priority,
        weight: formData.weight,
        timeout_ms: formData.timeout_ms,
        enabled: formData.enabled,
        auth_config: {
          auth_type: formData.auth_type,
          header_name: formData.auth_type === 'custom_header' ? formData.header_name : undefined,
          token: formData.token
        }
      };

      const result = await proxyApi.testEndpoint(testEndpoint);
      setTestResult({ success: true, message: result });
    } catch (error) {
      setTestResult({ 
        success: false, 
        message: error instanceof Error ? error.message : '连接测试失败' 
      });
    } finally {
      setTesting(false);
    }
  };

  const resetForm = () => {
    setFormData({
      name: '',
      url: '',
      path: '', // 默认为空
      model: '', // 默认为空
      priority: 1,
      weight: 100,
      timeout_ms: 30000,
      enabled: true,
      auth_type: 'api_key' as 'api_key' | 'bearer_token' | 'custom_header',
      header_name: 'x-api-key',
      token: ''
    });
    setSelectedStation('');
    setSelectedToken('');
    setStationTokens([]);
    setTestResult(null);
    setConfigMode('manual');
    // 重置API端点相关状态
    setApiEndpoints([]);
    setSelectedApiEndpoint('');
    setCustomEndpoint('');
  };

  const isFormValid = () => {
    return formData.name.trim() && 
           formData.url.trim() && 
           formData.priority > 0 &&
           formData.weight > 0 &&
           formData.timeout_ms > 0 &&
           formData.token.trim();
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="w-[calc(100vw-3rem)] max-w-5xl max-h-[85vh] overflow-y-auto my-4">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Target className="w-5 h-5" />
            {endpoint ? '编辑端点' : '添加端点'}
          </DialogTitle>
          <DialogDescription>
            {endpoint ? '修改现有代理端点的配置' : '创建新的代理端点，支持手动配置或从中转站导入'}
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-6">
          {/* 配置模式选择 */}
          <div className="space-y-3">
            <Label className="text-sm font-medium">配置方式</Label>
            <div className="flex gap-4">
              <div className="flex items-center space-x-2">
                <input
                  type="radio"
                  id="manual"
                  name="configMode"
                  checked={configMode === 'manual'}
                  onChange={() => setConfigMode('manual')}
                  className="w-4 h-4"
                />
                <Label htmlFor="manual" className="flex items-center gap-2 cursor-pointer">
                  <Settings className="w-4 h-4" />
                  手动配置
                </Label>
              </div>
              <div className="flex items-center space-x-2">
                <input
                  type="radio"
                  id="relay"
                  name="configMode"
                  checked={configMode === 'relay'}
                  onChange={() => setConfigMode('relay')}
                  className="w-4 h-4"
                />
                <Label htmlFor="relay" className="flex items-center gap-2 cursor-pointer">
                  <Import className="w-4 h-4" />
                  从中转站导入
                </Label>
              </div>
            </div>
          </div>

          <div className="border-t border-gray-200 dark:border-gray-700"></div>

          {/* 中转站配置（仅在relay模式显示） */}
          {configMode === 'relay' && (
            <Card>
              <CardHeader>
                <CardTitle className="flex items-center gap-2 text-base">
                  <Database className="w-4 h-4" />
                  中转站配置
                </CardTitle>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="grid grid-cols-2 gap-4">
                  <div className="space-y-2">
                    <Label htmlFor="relay-station">选择中转站</Label>
                    <Select 
                      value={selectedStation} 
                      onValueChange={setSelectedStation}
                      disabled={loadingStations}
                    >
                      <SelectTrigger id="relay-station">
                        <SelectValue placeholder={loadingStations ? "加载中转站列表..." : "请选择中转站"} />
                      </SelectTrigger>
                      <SelectContent>
                        {relayStations.map((station) => (
                          <SelectItem key={station.id} value={station.id}>
                            <div className="flex flex-col">
                              <span className="font-medium">{station.name}</span>
                              {station.description && (
                                <span className="text-xs text-muted-foreground">{station.description}</span>
                              )}
                            </div>
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>

                  <div className="space-y-2">
                    <Label htmlFor="station-token">选择Token</Label>
                    {selectedStation && relayStations.find(s => s.id === selectedStation)?.adapter === 'custom' ? (
                      <div className="p-2 bg-gray-50 dark:bg-gray-900 rounded text-sm text-muted-foreground">
                        自定义中转站将使用系统配置
                      </div>
                    ) : (
                      <Select 
                        value={selectedToken} 
                        onValueChange={setSelectedToken}
                        disabled={loadingTokens || !selectedStation}
                      >
                        <SelectTrigger id="station-token">
                          <SelectValue placeholder={loadingTokens ? "加载Token列表..." : "请选择Token"} />
                        </SelectTrigger>
                        <SelectContent>
                          {stationTokens.map((token) => (
                            <SelectItem key={token.id} value={token.id}>
                              <div className="flex flex-col">
                                <span className="font-medium">{token.name}</span>
                                <span className="text-xs text-muted-foreground font-mono">
                                  {token.token.substring(0, 8)}***
                                </span>
                              </div>
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    )}
                  </div>
                </div>
              </CardContent>
            </Card>
          )}

          {/* API 配置 */}
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2 text-base">
                <Link className="w-4 h-4" />
                API 配置
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="grid grid-cols-2 gap-4">
                <div className="space-y-2">
                  <Label htmlFor="endpoint-name">端点名称 *</Label>
                  <Input
                    id="endpoint-name"
                    value={formData.name}
                    onChange={(e) => setFormData({ ...formData, name: e.target.value })}
                    placeholder="例如：Claude API"
                    required
                  />
                </div>

                <div className="space-y-2">
                  <Label htmlFor="endpoint-url">完整API地址 *</Label>
                  {configMode === 'relay' ? (
                    <div className="relative">
                      <Input
                        id="endpoint-url"
                        value={formData.url}
                        placeholder="选择中转站后自动生成"
                        disabled
                        className="pr-10"
                      />
                      <div className="absolute right-2 top-1/2 transform -translate-y-1/2">
                        <Target className="w-4 h-4 text-muted-foreground" />
                      </div>
                    </div>
                  ) : (
                    <Input
                      id="endpoint-url"
                      value={formData.url}
                      onChange={(e) => setFormData({ ...formData, url: e.target.value })}
                      placeholder="https://api.anthropic.com/v1/messages"
                      required
                    />
                  )}
                  {configMode === 'relay' && (
                    <p className="text-xs text-muted-foreground">
                      地址将根据选择的API端点自动构建
                    </p>
                  )}
                </div>
              </div>

              {configMode === 'relay' && selectedStation && (
                <div className="space-y-4">
                  {/* API端点选择 */}
                  <div className="space-y-2">
                    <Label htmlFor="api-endpoint">API端点</Label>
                    <div className="flex gap-2">
                      <Select value={selectedApiEndpoint} onValueChange={handleEndpointChange}>
                        <SelectTrigger className="flex-1">
                          <SelectValue placeholder="选择API端点" />
                        </SelectTrigger>
                        <SelectContent>
                          {(() => {
                            const stationUrl = relayStations.find(s => s.id === selectedStation)?.api_url;
                            return stationUrl ? (
                              <SelectItem value={stationUrl}>
                                默认端点 ({stationUrl})
                              </SelectItem>
                            ) : null;
                          })()}
                          {apiEndpoints.map((endpoint) => (
                            <SelectItem key={endpoint.url} value={endpoint.url}>
                              <div className="flex items-center gap-2">
                                <div className={`w-2 h-2 rounded-full bg-${endpoint.color}-500`} />
                                <span className="font-medium">{endpoint.route}</span>
                                <span className="text-xs text-muted-foreground">
                                  ({endpoint.description})
                                </span>
                              </div>
                            </SelectItem>
                          ))}
                          <SelectItem value="custom">
                            <div className="flex items-center gap-2">
                              <Plus className="h-3 w-3" />
                              自定义端点
                            </div>
                          </SelectItem>
                        </SelectContent>
                      </Select>
                      <Button
                        type="button"
                        variant="outline"
                        size="icon"
                        onClick={loadApiEndpoints}
                        disabled={loadingEndpoints}
                      >
                        {loadingEndpoints ? (
                          <Loader2 className="h-4 w-4 animate-spin" />
                        ) : (
                          <RefreshCw className="h-4 w-4" />
                        )}
                      </Button>
                    </div>
                  </div>

                  {/* 自定义端点输入 */}
                  {selectedApiEndpoint === 'custom' && (
                    <div className="space-y-2">
                      <Label htmlFor="custom-endpoint">自定义端点URL</Label>
                      <Input
                        id="custom-endpoint"
                        value={customEndpoint}
                        onChange={(e) => {
                          setCustomEndpoint(e.target.value);
                          setFormData(prev => ({ ...prev, url: e.target.value }));
                        }}
                        placeholder="https://your-api-endpoint.com"
                        required
                      />
                    </div>
                  )}
                  
                  <div className="grid grid-cols-2 gap-4">
                    <div className="space-y-2">
                      <Label htmlFor="api-path">API 路径</Label>
                      <Input
                        id="api-path"
                        value={formData.path}
                        onChange={(e) => setFormData({ ...formData, path: e.target.value })}
                        placeholder="/v1/chat/completions"
                      />
                      <p className="text-xs text-muted-foreground">
                        留空使用基础URL，或输入自定义路径
                      </p>
                    </div>

                    <div className="space-y-2">
                      <Label htmlFor="model">模型名称</Label>
                      <Input
                        id="model"
                        value={formData.model}
                        onChange={(e) => setFormData({ ...formData, model: e.target.value })}
                        placeholder="claude-3-5-sonnet-20241022"
                      />
                      <p className="text-xs text-muted-foreground">
                        可选，用于标识和记录
                      </p>
                    </div>
                  </div>
                  
                  {/* 显示当前构建的完整URL */}
                  <div className="space-y-2">
                    <Label className="text-sm font-medium text-muted-foreground">预览完整URL</Label>
                    <div className="p-2 bg-gray-50 dark:bg-gray-900 rounded text-sm font-mono break-all">
                      {formData.url}
                    </div>
                  </div>
                </div>
              )}
            </CardContent>
          </Card>

          {/* 认证配置 */}
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2 text-base">
                <Key className="w-4 h-4" />
                认证配置
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="grid grid-cols-2 gap-4">
                <div className="space-y-2">
                  <Label htmlFor="auth-type">认证方式</Label>
                  <Select
                    value={formData.auth_type}
                    onValueChange={(value: 'api_key' | 'bearer_token' | 'custom_header') => 
                      setFormData({ ...formData, auth_type: value })
                    }
                    disabled={configMode === 'relay'}
                  >
                    <SelectTrigger>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="api_key">API Key</SelectItem>
                      <SelectItem value="bearer_token">Bearer Token</SelectItem>
                      <SelectItem value="custom_header">自定义Header</SelectItem>
                    </SelectContent>
                  </Select>
                </div>

                {formData.auth_type === 'custom_header' && (
                  <div className="space-y-2">
                    <Label htmlFor="header-name">Header名称</Label>
                    <Input
                      id="header-name"
                      value={formData.header_name}
                      onChange={(e) => setFormData({ ...formData, header_name: e.target.value })}
                      placeholder="x-api-key"
                    />
                  </div>
                )}
              </div>

              <div className="space-y-2">
                <Label htmlFor="endpoint-token">API Token *</Label>
                <Input
                  id="endpoint-token"
                  type="password"
                  value={formData.token}
                  onChange={(e) => setFormData({ ...formData, token: e.target.value })}
                  placeholder="输入API Token (系统会自动添加sk-前缀)"
                  disabled={configMode === 'relay' && !!selectedStation && stationTokens.length > 0 && selectedToken !== ''}
                />
                <p className="text-xs text-muted-foreground">
                  {configMode === 'relay' && selectedStation && relayStations.find(s => s.id === selectedStation)?.adapter === 'custom' 
                    ? "自定义中转站的token将直接使用，不添加前缀"
                    : "系统在请求上游时会自动为token添加 sk- 前缀"}
                </p>
              </div>
            </CardContent>
          </Card>

          {/* 高级配置 */}
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2 text-base">
                <Zap className="w-4 h-4" />
                高级配置
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="grid grid-cols-3 gap-4">
                <div className="space-y-2">
                  <Label htmlFor="endpoint-priority">优先级 *</Label>
                  <Input
                    id="endpoint-priority"
                    type="number"
                    value={formData.priority}
                    onChange={(e) => setFormData({ ...formData, priority: parseInt(e.target.value) || 1 })}
                    min="1"
                    max="100"
                    placeholder="1"
                  />
                  <p className="text-xs text-muted-foreground">数字越小优先级越高</p>
                </div>

                <div className="space-y-2">
                  <Label htmlFor="endpoint-weight">权重 *</Label>
                  <Input
                    id="endpoint-weight"
                    type="number"
                    value={formData.weight}
                    onChange={(e) => setFormData({ ...formData, weight: parseInt(e.target.value) || 100 })}
                    min="1"
                    max="1000"
                    placeholder="100"
                  />
                  <p className="text-xs text-muted-foreground">权重模式下的分配比例</p>
                </div>

                <div className="space-y-2">
                  <Label htmlFor="endpoint-timeout">超时时间（毫秒）*</Label>
                  <Input
                    id="endpoint-timeout"
                    type="number"
                    value={formData.timeout_ms}
                    onChange={(e) => setFormData({ ...formData, timeout_ms: parseInt(e.target.value) || 30000 })}
                    min="1000"
                    max="300000"
                    placeholder="30000"
                  />
                </div>
              </div>

              <div className="flex items-center space-x-2">
                <Switch
                  id="endpoint-enabled"
                  checked={formData.enabled}
                  onCheckedChange={(checked) => setFormData({ ...formData, enabled: checked })}
                />
                <Label htmlFor="endpoint-enabled">启用此端点</Label>
              </div>
            </CardContent>
          </Card>

          {/* 连接测试 */}
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2 text-base">
                <TestTube className="w-4 h-4" />
                连接测试
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <p className="text-sm text-muted-foreground">
                测试端点配置是否正确，包括网络连接和认证设置。
              </p>

              <Button
                onClick={handleTestConnection}
                disabled={testing || !isFormValid()}
                className="w-full"
              >
                {testing ? (
                  <>
                    <Loader2 className="w-4 h-4 mr-2 animate-spin" />
                    测试中...
                  </>
                ) : (
                  <>
                    <TestTube className="w-4 h-4 mr-2" />
                    测试连接
                  </>
                )}
              </Button>

              {testResult && (
                <div className={`p-3 rounded-lg ${
                  testResult.success 
                    ? 'bg-green-50 dark:bg-green-950/30 text-green-700 dark:text-green-300' 
                    : 'bg-red-50 dark:bg-red-950/30 text-red-700 dark:text-red-300'
                }`}>
                  <div className="flex items-center gap-2 mb-1">
                    <span className="font-medium">
                      {testResult.success ? '连接测试成功' : '连接测试失败'}
                    </span>
                  </div>
                  <p className="text-sm">{testResult.message}</p>
                </div>
              )}
            </CardContent>
          </Card>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            取消
          </Button>
          <Button onClick={handleSave} disabled={saving || !isFormValid()}>
            {saving ? (
              <>
                <Loader2 className="w-4 h-4 mr-2 animate-spin" />
                保存中...
              </>
            ) : (
              <>
                <Plus className="w-4 h-4 mr-2" />
                {endpoint ? '更新端点' : '添加端点'}
              </>
            )}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
};

export default ProxyEndpointDialog;