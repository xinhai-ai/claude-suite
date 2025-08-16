// src/components/ProxySettingsDialog.tsx - 代理服务设置对话框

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
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { useProxyConfig, useProxyLogConfig } from '@/hooks/useProxy';
import type { ProxyConfig, LogDatabaseConfig } from '@/types/proxy';
import { Loader2, Settings, Network, FileText } from 'lucide-react';

interface ProxySettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSettingsSaved?: () => void;
}

const ProxySettingsDialog: React.FC<ProxySettingsDialogProps> = ({
  open,
  onOpenChange,
  onSettingsSaved
}) => {
  const { config, saveConfig } = useProxyConfig();
  const { logConfig, updateLogConfig } = useProxyLogConfig();
  const [localConfig, setLocalConfig] = useState<ProxyConfig | null>(null);
  const [localLogConfig, setLocalLogConfig] = useState<LogDatabaseConfig | null>(null);
  const [saving, setSaving] = useState(false);
  const [activeTab, setActiveTab] = useState('basic');

  useEffect(() => {
    if (config) {
      setLocalConfig({ ...config });
    }
  }, [config]);

  useEffect(() => {
    if (logConfig) {
      setLocalLogConfig({ ...logConfig });
    }
  }, [logConfig]);

  const handleSave = async () => {
    if (!localConfig || !localLogConfig) return;
    
    try {
      setSaving(true);
      await saveConfig(localConfig);
      await updateLogConfig(localLogConfig);
      onSettingsSaved?.();
      onOpenChange(false);
    } catch (error) {
      console.error('保存设置失败:', error);
    } finally {
      setSaving(false);
    }
  };

  if (!localConfig || !localLogConfig) {
    return null;
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="w-[calc(100vw-3rem)] max-w-5xl max-h-[85vh] overflow-y-auto my-4">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Settings className="w-5 h-5" />
            代理服务设置
          </DialogTitle>
          <DialogDescription>
            配置本地代理服务的各项参数，包括端口、负载均衡和日志设置
          </DialogDescription>
        </DialogHeader>

        <Tabs value={activeTab} onValueChange={setActiveTab} className="w-full">
          <TabsList className="grid w-full grid-cols-3">
            <TabsTrigger value="basic" className="flex items-center gap-2">
              <Network className="w-4 h-4" />
              基础设置
            </TabsTrigger>
            <TabsTrigger value="network" className="flex items-center gap-2">
              <Network className="w-4 h-4" />
              网络代理
            </TabsTrigger>
            <TabsTrigger value="logging" className="flex items-center gap-2">
              <FileText className="w-4 h-4" />
              日志设置
            </TabsTrigger>
          </TabsList>

          {/* Basic Settings */}
          <TabsContent value="basic" className="space-y-4">
            <Card>
              <CardHeader>
                <CardTitle className="text-base">本地代理配置</CardTitle>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="flex items-center space-x-2">
                  <Switch
                    id="proxy-enabled"
                    checked={localConfig.local_proxy.enabled}
                    onCheckedChange={(checked) =>
                      setLocalConfig({
                        ...localConfig,
                        local_proxy: { ...localConfig.local_proxy, enabled: checked }
                      })
                    }
                  />
                  <Label htmlFor="proxy-enabled">启用代理服务</Label>
                </div>

                <div className="flex items-center space-x-2">
                  <Switch
                    id="skip-local-auth"
                    checked={localConfig.local_proxy.skip_local_auth || false}
                    onCheckedChange={(checked) =>
                      setLocalConfig({
                        ...localConfig,
                        local_proxy: { ...localConfig.local_proxy, skip_local_auth: checked }
                      })
                    }
                  />
                  <div className="flex flex-col">
                    <Label htmlFor="skip-local-auth">跳过本地token鉴权</Label>
                    <p className="text-xs text-muted-foreground">
                      在本地电脑使用时可跳过token验证，提高访问便利性
                    </p>
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-4">
                  <div className="space-y-2">
                    <Label htmlFor="proxy-host">监听地址</Label>
                    <Input
                      id="proxy-host"
                      value={localConfig.local_proxy.host}
                      onChange={(e) =>
                        setLocalConfig({
                          ...localConfig,
                          local_proxy: { ...localConfig.local_proxy, host: e.target.value }
                        })
                      }
                      placeholder="127.0.0.1"
                    />
                  </div>

                  <div className="space-y-2">
                    <Label htmlFor="proxy-port">监听端口</Label>
                    <Input
                      id="proxy-port"
                      type="number"
                      value={localConfig.local_proxy.port}
                      onChange={(e) =>
                        setLocalConfig({
                          ...localConfig,
                          local_proxy: { ...localConfig.local_proxy, port: parseInt(e.target.value) || 3128 }
                        })
                      }
                      placeholder="3128"
                      min="1024"
                      max="65535"
                    />
                  </div>
                </div>

                <div className="p-3 bg-blue-50 dark:bg-blue-950/30 rounded-lg">
                  <p className="text-sm text-blue-700 dark:text-blue-300">
                    <strong>使用说明：</strong> 启动服务后，设置环境变量 
                    <code className="mx-1 px-1 bg-blue-100 dark:bg-blue-900 rounded">
                      ANTHROPIC_BASE_URL=http://{localConfig.local_proxy.host}:{localConfig.local_proxy.port}
                    </code> 
                    {localConfig.local_proxy.skip_local_auth ? (
                      <>即可直接通过本地代理访问Claude API，无需额外token配置。</>
                    ) : (
                      <>并设置有效的 <code className="mx-1 px-1 bg-blue-100 dark:bg-blue-900 rounded">ANTHROPIC_AUTH_TOKEN</code> 即可通过本地代理访问Claude API。</>
                    )}
                  </p>
                  {localConfig.local_proxy.skip_local_auth && (
                    <p className="text-sm text-yellow-700 dark:text-yellow-300 mt-2">
                      <strong>注意：</strong> 跳过本地鉴权模式适用于本地开发环境，请确保网络安全。
                    </p>
                  )}
                </div>
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle className="text-base">负载均衡设置</CardTitle>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="space-y-2">
                  <Label htmlFor="lb-strategy">负载均衡策略</Label>
                  <Select
                    value={localConfig.load_balancing.strategy}
                    onValueChange={(value: any) =>
                      setLocalConfig({
                        ...localConfig,
                        load_balancing: { ...localConfig.load_balancing, strategy: value }
                      })
                    }
                  >
                    <SelectTrigger>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="priority">优先级模式</SelectItem>
                      <SelectItem value="round_robin">轮询模式</SelectItem>
                      <SelectItem value="weighted">权重模式</SelectItem>
                    </SelectContent>
                  </Select>
                </div>

                <div className="space-y-2">
                  <Label htmlFor="retry-attempts">重试次数</Label>
                  <Input
                    id="retry-attempts"
                    type="number"
                    value={localConfig.load_balancing.retry_attempts}
                    onChange={(e) =>
                      setLocalConfig({
                        ...localConfig,
                        load_balancing: { 
                          ...localConfig.load_balancing, 
                          retry_attempts: parseInt(e.target.value) || 2 
                        }
                      })
                    }
                    min="0"
                    max="10"
                  />
                </div>

                <div className="text-sm text-muted-foreground space-y-1">
                  <p><strong>优先级模式：</strong>始终使用优先级最高（数字最小）的端点</p>
                  <p><strong>轮询模式：</strong>依次轮流使用所有启用的端点</p>
                  <p><strong>权重模式：</strong>根据端点权重比例分配请求</p>
                </div>
              </CardContent>
            </Card>
          </TabsContent>

          {/* Global Network Proxy */}
          <TabsContent value="network" className="space-y-4">
            <Card>
              <CardHeader>
                <CardTitle className="text-base">全局网络代理</CardTitle>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="flex items-center space-x-2">
                  <Switch
                    id="global-network-proxy-enabled"
                    checked={!!localConfig.global_network_proxy}
                    onCheckedChange={(checked) =>
                      setLocalConfig({
                        ...localConfig,
                        global_network_proxy: checked ? {
                          proxy_type: 'Http',
                          host: '',
                          port: 8080,
                          use_tls: false
                        } : undefined
                      })
                    }
                  />
                  <Label htmlFor="global-network-proxy-enabled">启用全局网络代理</Label>
                </div>

                {localConfig.global_network_proxy && (
                  <div className="space-y-4 pl-6 border-l-2 border-blue-200">
                    <div className="space-y-2">
                      <Label htmlFor="global-proxy-type">代理类型</Label>
                      <Select
                        value={localConfig.global_network_proxy.proxy_type}
                        onValueChange={(value: 'Http' | 'Https' | 'Socks5') => {
                          if (!localConfig.global_network_proxy) return;
                          setLocalConfig({
                            ...localConfig,
                            global_network_proxy: {
                              ...localConfig.global_network_proxy,
                              proxy_type: value,
                              port: value === 'Socks5' ? 1080 : 8080
                            }
                          });
                        }}
                      >
                        <SelectTrigger>
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem value="Http">HTTP代理</SelectItem>
                          <SelectItem value="Https">HTTPS代理</SelectItem>
                          <SelectItem value="Socks5">SOCKS5代理</SelectItem>
                        </SelectContent>
                      </Select>
                    </div>

                    <div className="grid grid-cols-2 gap-4">
                      <div className="space-y-2">
                        <Label htmlFor="global-proxy-host">代理主机</Label>
                        <Input
                          id="global-proxy-host"
                          value={localConfig.global_network_proxy.host}
                          onChange={(e) => {
                            if (!localConfig.global_network_proxy) return;
                            setLocalConfig({
                              ...localConfig,
                              global_network_proxy: {
                                ...localConfig.global_network_proxy,
                                host: e.target.value
                              }
                            });
                          }}
                          placeholder="127.0.0.1"
                        />
                      </div>

                      <div className="space-y-2">
                        <Label htmlFor="global-proxy-port">代理端口</Label>
                        <Input
                          id="global-proxy-port"
                          type="number"
                          value={localConfig.global_network_proxy.port}
                          onChange={(e) => {
                            if (!localConfig.global_network_proxy) return;
                            setLocalConfig({
                              ...localConfig,
                              global_network_proxy: {
                                ...localConfig.global_network_proxy,
                                port: parseInt(e.target.value) || 8080
                              }
                            });
                          }}
                          placeholder="8080"
                          min="1"
                          max="65535"
                        />
                      </div>
                    </div>

                    <div className="grid grid-cols-2 gap-4">
                      <div className="space-y-2">
                        <Label htmlFor="global-proxy-username">用户名（可选）</Label>
                        <Input
                          id="global-proxy-username"
                          value={localConfig.global_network_proxy.username || ''}
                          onChange={(e) => {
                            if (!localConfig.global_network_proxy) return;
                            setLocalConfig({
                              ...localConfig,
                              global_network_proxy: {
                                ...localConfig.global_network_proxy,
                                username: e.target.value || undefined
                              }
                            });
                          }}
                          placeholder="可选"
                        />
                      </div>

                      <div className="space-y-2">
                        <Label htmlFor="global-proxy-password">密码（可选）</Label>
                        <Input
                          id="global-proxy-password"
                          type="password"
                          value={localConfig.global_network_proxy.password || ''}
                          onChange={(e) => {
                            if (!localConfig.global_network_proxy) return;
                            setLocalConfig({
                              ...localConfig,
                              global_network_proxy: {
                                ...localConfig.global_network_proxy,
                                password: e.target.value || undefined
                              }
                            });
                          }}
                          placeholder="可选"
                        />
                      </div>
                    </div>

                    <div className="flex items-center space-x-2">
                      <Switch
                        id="global-proxy-use-tls"
                        checked={localConfig.global_network_proxy.use_tls}
                        onCheckedChange={(checked) => {
                          if (!localConfig.global_network_proxy) return;
                          setLocalConfig({
                            ...localConfig,
                            global_network_proxy: {
                              ...localConfig.global_network_proxy,
                              use_tls: checked
                            }
                          });
                        }}
                      />
                      <Label htmlFor="global-proxy-use-tls">使用TLS加密</Label>
                    </div>
                  </div>
                )}

                <div className="p-3 bg-yellow-50 dark:bg-yellow-950/30 rounded-lg">
                  <p className="text-sm text-yellow-700 dark:text-yellow-300">
                    <strong>全局网络代理说明：</strong> 所有端点将统一使用这里配置的网络代理进行连接。
                    如果您的网络环境需要通过代理服务器访问外部API，请在这里配置。
                  </p>
                </div>
              </CardContent>
            </Card>
          </TabsContent>

          {/* Logging Settings */}
          <TabsContent value="logging" className="space-y-4">
            <Card>
              <CardHeader>
                <CardTitle className="text-base">日志基础配置</CardTitle>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="space-y-2">
                  <Label htmlFor="log-level">日志级别</Label>
                  <Select
                    value={localConfig.logging.level}
                    onValueChange={(value: any) =>
                      setLocalConfig({
                        ...localConfig,
                        logging: { ...localConfig.logging, level: value }
                      })
                    }
                  >
                    <SelectTrigger>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="debug">Debug（调试）</SelectItem>
                      <SelectItem value="info">Info（信息）</SelectItem>
                      <SelectItem value="warn">Warn（警告）</SelectItem>
                      <SelectItem value="error">Error（错误）</SelectItem>
                    </SelectContent>
                  </Select>
                </div>

  
                <div className="p-3 bg-yellow-50 dark:bg-yellow-950/30 rounded-lg">
                  <p className="text-sm text-yellow-700 dark:text-yellow-300">
                    <strong>注意：</strong> Debug级别会记录详细的请求和响应内容，可能包含敏感信息。生产环境建议使用Info级别。
                  </p>
                </div>
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle className="text-base">数据库日志管理</CardTitle>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="flex items-center space-x-2">
                  <Switch
                    id="auto-cleanup"
                    checked={localLogConfig.auto_cleanup_enabled}
                    onCheckedChange={(checked) =>
                      setLocalLogConfig({
                        ...localLogConfig,
                        auto_cleanup_enabled: checked
                      })
                    }
                  />
                  <Label htmlFor="auto-cleanup">启用自动清理</Label>
                </div>

                <div className="grid grid-cols-2 gap-4">
                  <div className="space-y-2">
                    <Label htmlFor="max-entries">最大日志条数</Label>
                    <Input
                      id="max-entries"
                      type="number"
                      value={localLogConfig.max_entries}
                      onChange={(e) =>
                        setLocalLogConfig({
                          ...localLogConfig,
                          max_entries: parseInt(e.target.value) || 100000
                        })
                      }
                      min="1000"
                      max="1000000"
                      step="1000"
                    />
                    <p className="text-xs text-muted-foreground">
                      超过此条数时自动删除最老的日志记录
                    </p>
                  </div>

                  <div className="space-y-2">
                    <Label htmlFor="cleanup-threshold">清理触发阈值（%）</Label>
                    <Input
                      id="cleanup-threshold"
                      type="number"
                      value={localLogConfig.cleanup_threshold_percent}
                      onChange={(e) =>
                        setLocalLogConfig({
                          ...localLogConfig,
                          cleanup_threshold_percent: parseInt(e.target.value) || 90
                        })
                      }
                      min="70"
                      max="95"
                    />
                    <p className="text-xs text-muted-foreground">
                      达到最大条数的此百分比时触发清理
                    </p>
                  </div>
                </div>

                <div className="space-y-2">
                  <Label htmlFor="cleanup-batch">清理批次大小</Label>
                  <Input
                    id="cleanup-batch"
                    type="number"
                    value={localLogConfig.cleanup_batch_size}
                    onChange={(e) =>
                      setLocalLogConfig({
                        ...localLogConfig,
                        cleanup_batch_size: parseInt(e.target.value) || 1000
                      })
                    }
                    min="100"
                    max="10000"
                    step="100"
                  />
                  <p className="text-xs text-muted-foreground">
                    每次清理操作删除的日志条数
                  </p>
                </div>

                <div className="p-3 bg-blue-50 dark:bg-blue-950/30 rounded-lg">
                  <p className="text-sm text-blue-700 dark:text-blue-300">
                    <strong>自动清理说明：</strong> 当日志数量达到最大条数的 {localLogConfig.cleanup_threshold_percent}% 
                    （即 {Math.floor(localLogConfig.max_entries * localLogConfig.cleanup_threshold_percent / 100)} 条）时，
                    系统会自动删除最老的日志，保留最新的 {localLogConfig.max_entries.toLocaleString()} 条记录。
                  </p>
                </div>

                {localLogConfig.auto_cleanup_enabled && (
                  <div className="p-3 bg-green-50 dark:bg-green-950/30 rounded-lg">
                    <p className="text-sm text-green-700 dark:text-green-300">
                      <strong>✅ 自动清理已启用</strong> - 系统会自动管理日志存储空间，无需手动干预。
                    </p>
                  </div>
                )}
              </CardContent>
            </Card>
          </TabsContent>
        </Tabs>

        <DialogFooter className="px-0">
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            取消
          </Button>
          <Button onClick={handleSave} disabled={saving}>
            {saving ? (
              <>
                <Loader2 className="w-4 h-4 mr-2 animate-spin" />
                保存中...
              </>
            ) : (
              '保存设置'
            )}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
};

export default ProxySettingsDialog;