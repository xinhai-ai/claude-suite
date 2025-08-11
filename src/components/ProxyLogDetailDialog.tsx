// src/components/ProxyLogDetailDialog.tsx - 代理日志详情对话框

import React, { useState } from 'react';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { ScrollArea } from '@/components/ui/scroll-area';
import { Button } from '@/components/ui/button';
import {
  Globe,
  Activity,
  Server,
  ArrowRight,
  Copy,
  CheckCircle,
  XCircle,
  AlertCircle,
  RotateCcw,
  Database,
  FileText,
  Target,
  Timer,
  Hash,
  User,
  Code,
  Eye,
} from 'lucide-react';
import type { ProxyLogEntry, RetryDetail } from '@/types/proxy';

interface ProxyLogDetailDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  logEntry: ProxyLogEntry | null;
}

const ProxyLogDetailDialog: React.FC<ProxyLogDetailDialogProps> = ({
  open,
  onOpenChange,
  logEntry,
}) => {
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState('overview');

  if (!logEntry) return null;

  const copyToClipboard = async (text: string, fieldName: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedField(fieldName);
      setTimeout(() => setCopiedField(null), 2000);
    } catch (error) {
      console.error('复制失败:', error);
    }
  };

  const formatJson = (jsonString: string | undefined) => {
    if (!jsonString) return null;
    try {
      return JSON.stringify(JSON.parse(jsonString), null, 2);
    } catch {
      return jsonString;
    }
  };

  const parseRetryDetails = (retryDetailsJson: string | undefined): RetryDetail[] => {
    if (!retryDetailsJson) return [];
    try {
      return JSON.parse(retryDetailsJson);
    } catch {
      return [];
    }
  };

  const getStatusIcon = (statusCode: number) => {
    if (statusCode >= 200 && statusCode < 300) {
      return <CheckCircle className="w-4 h-4 text-green-500" />;
    } else if (statusCode >= 400) {
      return <XCircle className="w-4 h-4 text-red-500" />;
    } else {
      return <AlertCircle className="w-4 h-4 text-yellow-500" />;
    }
  };

  const getStatusColor = (statusCode: number) => {
    if (statusCode >= 200 && statusCode < 300) {
      return 'text-green-600 bg-green-50 border-green-200';
    } else if (statusCode >= 400) {
      return 'text-red-600 bg-red-50 border-red-200';
    } else {
      return 'text-yellow-600 bg-yellow-50 border-yellow-200';
    }
  };

  const retryDetails = parseRetryDetails(logEntry.retry_details);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-6xl h-[80vh] flex flex-col">
        <DialogHeader className="flex-shrink-0">
          <DialogTitle className="flex items-center gap-3">
            <FileText className="w-5 h-5" />
            请求详情 - {logEntry.request_id.substring(0, 8)}
            <Badge variant="outline" className="ml-auto">
              {new Date(logEntry.timestamp).toLocaleString()}
            </Badge>
          </DialogTitle>
        </DialogHeader>

        <div className="flex-1 min-h-0">
          <Tabs value={activeTab} onValueChange={setActiveTab} className="h-full flex flex-col">
            <TabsList className="grid w-full grid-cols-5 flex-shrink-0">
              <TabsTrigger value="overview">概览</TabsTrigger>
              <TabsTrigger value="request">请求详情</TabsTrigger>
              <TabsTrigger value="response">响应详情</TabsTrigger>
              <TabsTrigger value="retry">重试记录</TabsTrigger>
              <TabsTrigger value="debug">调试信息</TabsTrigger>
            </TabsList>

            <TabsContent value="overview" className="flex-1 mt-4 overflow-auto">
              <div className="space-y-6 pr-2">
                  {/* 基本信息 */}
                  <Card>
                    <CardHeader>
                      <CardTitle className="flex items-center gap-2">
                        <Hash className="w-4 h-4" />
                        基本信息
                      </CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-4">
                      <div className="grid grid-cols-2 gap-4">
                        <div className="space-y-3">
                          <div>
                            <label className="text-sm font-medium text-muted-foreground">请求ID</label>
                            <div className="flex items-center gap-2">
                              <code className="font-mono text-sm bg-muted px-2 py-1 rounded">
                                {logEntry.request_id}
                              </code>
                              <Button
                                variant="ghost"
                                size="sm"
                                onClick={() => copyToClipboard(logEntry.request_id, 'request_id')}
                              >
                                {copiedField === 'request_id' ? (
                                  <CheckCircle className="w-3 h-3 text-green-500" />
                                ) : (
                                  <Copy className="w-3 h-3" />
                                )}
                              </Button>
                            </div>
                          </div>
                          
                          <div>
                            <label className="text-sm font-medium text-muted-foreground">端点</label>
                            <div className="flex items-center gap-2">
                              <Target className="w-4 h-4 text-blue-500" />
                              <span className="font-medium">{logEntry.endpoint_name}</span>
                              <Badge variant="secondary" className="text-xs">
                                {logEntry.endpoint_id}
                              </Badge>
                            </div>
                          </div>

                          <div>
                            <label className="text-sm font-medium text-muted-foreground">客户端IP</label>
                            <div className="flex items-center gap-2">
                              <User className="w-4 h-4 text-gray-500" />
                              <span className="font-mono">{logEntry.client_ip}</span>
                            </div>
                          </div>
                        </div>

                        <div className="space-y-3">
                          <div>
                            <label className="text-sm font-medium text-muted-foreground">请求方法</label>
                            <div className="flex items-center gap-2">
                              <Badge variant="outline">{logEntry.method}</Badge>
                              <code className="text-sm">{logEntry.path}</code>
                            </div>
                          </div>

                          <div>
                            <label className="text-sm font-medium text-muted-foreground">状态码</label>
                            <div className="flex items-center gap-2">
                              {getStatusIcon(logEntry.status_code)}
                              <Badge className={getStatusColor(logEntry.status_code)}>
                                {logEntry.status_code}
                              </Badge>
                            </div>
                          </div>

                          <div>
                            <label className="text-sm font-medium text-muted-foreground">是否流式</label>
                            <Badge variant={logEntry.is_stream ? "default" : "secondary"}>
                              {logEntry.is_stream ? "流式请求" : "普通请求"}
                            </Badge>
                          </div>
                        </div>
                      </div>
                    </CardContent>
                  </Card>

                  {/* 性能指标 */}
                  <Card>
                    <CardHeader>
                      <CardTitle className="flex items-center gap-2">
                        <Activity className="w-4 h-4" />
                        性能指标
                      </CardTitle>
                    </CardHeader>
                    <CardContent>
                      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
                        <div className="text-center p-3 bg-muted/50 rounded-lg">
                          <Timer className="w-5 h-5 mx-auto mb-2 text-blue-500" />
                          <div className="text-lg font-bold">{logEntry.duration_ms}ms</div>
                          <div className="text-xs text-muted-foreground">响应时间</div>
                        </div>
                        
                        <div className="text-center p-3 bg-muted/50 rounded-lg">
                          <Database className="w-5 h-5 mx-auto mb-2 text-green-500" />
                          <div className="text-lg font-bold">
                            {((logEntry.request_size || 0) / 1024).toFixed(1)}KB
                          </div>
                          <div className="text-xs text-muted-foreground">请求大小</div>
                        </div>
                        
                        <div className="text-center p-3 bg-muted/50 rounded-lg">
                          <Database className="w-5 h-5 mx-auto mb-2 text-orange-500" />
                          <div className="text-lg font-bold">
                            {((logEntry.response_size || 0) / 1024).toFixed(1)}KB
                          </div>
                          <div className="text-xs text-muted-foreground">响应大小</div>
                        </div>
                        
                        <div className="text-center p-3 bg-muted/50 rounded-lg">
                          <Hash className="w-5 h-5 mx-auto mb-2 text-purple-500" />
                          <div className="text-lg font-bold">
                            {(logEntry.input_tokens || 0) + (logEntry.output_tokens || 0) + (logEntry.cache_creation_input_tokens || 0) + (logEntry.cache_read_input_tokens || 0)}
                          </div>
                          <div className="text-xs text-muted-foreground">总Token数</div>
                        </div>
                      </div>
                    </CardContent>
                  </Card>

                  {/* Token详情 */}
                  {(logEntry.input_tokens || logEntry.output_tokens || logEntry.cache_creation_input_tokens || logEntry.cache_read_input_tokens) && (
                    <Card>
                      <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                          <Hash className="w-4 h-4" />
                          Token使用详情
                        </CardTitle>
                      </CardHeader>
                      <CardContent>
                        <div className="grid grid-cols-2 md:grid-cols-3 gap-4">
                          <div className="text-center p-3 bg-muted/50 rounded-lg">
                            <div className="text-lg font-bold text-blue-600">
                              {(logEntry.input_tokens || 0).toLocaleString()}
                            </div>
                            <div className="text-xs text-muted-foreground">输入Token</div>
                          </div>
                          <div className="text-center p-3 bg-muted/50 rounded-lg">
                            <div className="text-lg font-bold text-green-600">
                              {(logEntry.output_tokens || 0).toLocaleString()}
                            </div>
                            <div className="text-xs text-muted-foreground">输出Token</div>
                          </div>
                          <div className="text-center p-3 bg-muted/50 rounded-lg">
                            <div className="text-lg font-bold text-purple-600">
                              {logEntry.model || '未知模型'}
                            </div>
                            <div className="text-xs text-muted-foreground">使用模型</div>
                          </div>
                          {(logEntry.cache_creation_input_tokens || logEntry.cache_read_input_tokens) && (
                            <>
                              {logEntry.cache_creation_input_tokens && (
                                <div className="text-center p-3 bg-muted/50 rounded-lg">
                                  <div className="text-lg font-bold text-orange-600">
                                    {logEntry.cache_creation_input_tokens.toLocaleString()}
                                  </div>
                                  <div className="text-xs text-muted-foreground">缓存创建Token</div>
                                </div>
                              )}
                              {logEntry.cache_read_input_tokens && (
                                <div className="text-center p-3 bg-muted/50 rounded-lg">
                                  <div className="text-lg font-bold text-cyan-600">
                                    {logEntry.cache_read_input_tokens.toLocaleString()}
                                  </div>
                                  <div className="text-xs text-muted-foreground">缓存读取Token</div>
                                </div>
                              )}
                            </>
                          )}
                        </div>
                      </CardContent>
                    </Card>
                  )}
                </div>
            </TabsContent>

            <TabsContent value="request" className="flex-1 mt-4 overflow-auto">
              <ScrollArea className="h-full">
                <div className="space-y-4 pr-2">
                  {/* 客户端请求Headers */}
                  {logEntry.client_request_headers && (
                    <Card>
                      <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                          <ArrowRight className="w-4 h-4" />
                          客户端请求Headers
                        </CardTitle>
                      </CardHeader>
                      <CardContent>
                        <div className="relative">
                          <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto">
                            <code>{formatJson(logEntry.client_request_headers)}</code>
                          </pre>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="absolute top-2 right-2"
                            onClick={() => copyToClipboard(formatJson(logEntry.client_request_headers) || '', 'client_headers')}
                          >
                            {copiedField === 'client_headers' ? (
                              <CheckCircle className="w-3 h-3 text-green-500" />
                            ) : (
                              <Copy className="w-3 h-3" />
                            )}
                          </Button>
                        </div>
                      </CardContent>
                    </Card>
                  )}

                  {/* 客户端请求Body */}
                  {logEntry.client_request_body && (
                    <Card>
                      <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                          <Code className="w-4 h-4" />
                          客户端请求Body
                        </CardTitle>
                      </CardHeader>
                      <CardContent>
                        <div className="relative">
                          <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto max-h-64">
                            <code>{formatJson(logEntry.client_request_body)}</code>
                          </pre>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="absolute top-2 right-2"
                            onClick={() => copyToClipboard(logEntry.client_request_body || '', 'client_body')}
                          >
                            {copiedField === 'client_body' ? (
                              <CheckCircle className="w-3 h-3 text-green-500" />
                            ) : (
                              <Copy className="w-3 h-3" />
                            )}
                          </Button>
                        </div>
                      </CardContent>
                    </Card>
                  )}
                </div>
              </ScrollArea>
            </TabsContent>

            <TabsContent value="response" className="flex-1 mt-4">
              <ScrollArea className="h-full">
                <div className="space-y-4">
                  {/* 服务器响应Headers */}
                  {logEntry.server_response_headers && (
                    <Card>
                      <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                          <Server className="w-4 h-4" />
                          服务器响应Headers
                        </CardTitle>
                      </CardHeader>
                      <CardContent>
                        <div className="relative">
                          <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto">
                            <code>{formatJson(logEntry.server_response_headers)}</code>
                          </pre>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="absolute top-2 right-2"
                            onClick={() => copyToClipboard(formatJson(logEntry.server_response_headers) || '', 'server_headers')}
                          >
                            {copiedField === 'server_headers' ? (
                              <CheckCircle className="w-3 h-3 text-green-500" />
                            ) : (
                              <Copy className="w-3 h-3" />
                            )}
                          </Button>
                        </div>
                      </CardContent>
                    </Card>
                  )}

                  {/* 服务器响应Body */}
                  {logEntry.server_response_body && (
                    <Card>
                      <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                          <FileText className="w-4 h-4" />
                          服务器响应Body
                        </CardTitle>
                      </CardHeader>
                      <CardContent>
                        <div className="relative">
                          <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto max-h-96">
                            <code>{formatJson(logEntry.server_response_body)}</code>
                          </pre>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="absolute top-2 right-2"
                            onClick={() => copyToClipboard(logEntry.server_response_body || '', 'server_body')}
                          >
                            {copiedField === 'server_body' ? (
                              <CheckCircle className="w-3 h-3 text-green-500" />
                            ) : (
                              <Copy className="w-3 h-3" />
                            )}
                          </Button>
                        </div>
                      </CardContent>
                    </Card>
                  )}

                  {/* 错误信息 */}
                  {logEntry.error_message && (
                    <Card>
                      <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                          <XCircle className="w-4 h-4 text-red-500" />
                          错误信息
                        </CardTitle>
                      </CardHeader>
                      <CardContent>
                        <div className="p-3 bg-red-50 border border-red-200 rounded-lg">
                          <p className="text-sm text-red-700">{logEntry.error_message}</p>
                        </div>
                      </CardContent>
                    </Card>
                  )}
                </div>
              </ScrollArea>
            </TabsContent>

            <TabsContent value="retry" className="flex-1 mt-4">
              <ScrollArea className="h-full">
                <div className="space-y-4">
                  <Card>
                    <CardHeader>
                      <CardTitle className="flex items-center gap-2">
                        <RotateCcw className="w-4 h-4" />
                        重试记录
                        <Badge variant="outline" className="ml-auto">
                          {logEntry.attempt_count || 1} 次尝试
                        </Badge>
                      </CardTitle>
                    </CardHeader>
                    <CardContent>
                      {retryDetails.length > 0 ? (
                        <div className="space-y-3">
                          {retryDetails.map((retry, index) => (
                            <div key={index} className="border rounded-lg p-3">
                              <div className="flex items-center justify-between mb-2">
                                <div className="flex items-center gap-2">
                                  <Badge variant="outline">第 {retry.attempt} 次</Badge>
                                  <span className="text-sm font-medium">{retry.endpoint_name}</span>
                                </div>
                                <div className="flex items-center gap-2">
                                  {retry.status_code ? (
                                    <Badge className={getStatusColor(retry.status_code)}>
                                      {retry.status_code}
                                    </Badge>
                                  ) : (
                                    <Badge variant="destructive">失败</Badge>
                                  )}
                                  <span className="text-sm text-muted-foreground">
                                    {retry.duration_ms}ms
                                  </span>
                                </div>
                              </div>
                              {retry.error_message && (
                                <div className="text-sm text-red-600 bg-red-50 p-2 rounded">
                                  {retry.error_message}
                                </div>
                              )}
                              <div className="text-xs text-muted-foreground mt-1">
                                {new Date(retry.timestamp).toLocaleString()}
                              </div>
                            </div>
                          ))}
                        </div>
                      ) : (
                        // 即使没有重试记录，也显示第一次请求的详情
                        <div className="space-y-3">
                          <div className="border rounded-lg p-3">
                            <div className="flex items-center justify-between mb-2">
                              <div className="flex items-center gap-2">
                                <Badge variant="outline">第 1 次</Badge>
                                <span className="text-sm font-medium">{logEntry.endpoint_name}</span>
                              </div>
                              <div className="flex items-center gap-2">
                                <Badge className={getStatusColor(logEntry.status_code)}>
                                  {logEntry.status_code}
                                </Badge>
                                <span className="text-sm text-muted-foreground">
                                  {logEntry.duration_ms}ms
                                </span>
                              </div>
                            </div>
                            {logEntry.error_message && (
                              <div className="text-sm text-red-600 bg-red-50 p-2 rounded">
                                {logEntry.error_message}
                              </div>
                            )}
                            <div className="text-xs text-muted-foreground mt-1">
                              {new Date(logEntry.timestamp).toLocaleString()}
                            </div>
                          </div>
                        </div>
                      )}
                    </CardContent>
                  </Card>

                  {/* 负载均衡路径 */}
                  {logEntry.load_balancing_path && (
                    <Card>
                      <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                          <Globe className="w-4 h-4" />
                          负载均衡路径
                        </CardTitle>
                      </CardHeader>
                      <CardContent>
                        <div className="p-3 bg-muted rounded-lg">
                          <p className="text-sm">{logEntry.load_balancing_path}</p>
                        </div>
                      </CardContent>
                    </Card>
                  )}
                </div>
              </ScrollArea>
            </TabsContent>

            <TabsContent value="debug" className="flex-1 mt-4">
              <ScrollArea className="h-full">
                <div className="space-y-4">
                  <Card>
                    <CardHeader>
                      <CardTitle className="flex items-center gap-2">
                        <Eye className="w-4 h-4" />
                        调试信息
                        {logEntry.debug_mode && (
                          <Badge variant="default">Debug模式</Badge>
                        )}
                      </CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-4">
                      <div className="grid grid-cols-2 gap-4">
                        <div>
                          <label className="text-sm font-medium text-muted-foreground">网络代理类型</label>
                          <p className="text-sm">{logEntry.network_proxy_type || '直连'}</p>
                        </div>
                        <div>
                          <label className="text-sm font-medium text-muted-foreground">Debug模式</label>
                          <Badge variant={logEntry.debug_mode ? "default" : "secondary"}>
                            {logEntry.debug_mode ? "启用" : "禁用"}
                          </Badge>
                        </div>
                      </div>

                      {/* 完整的请求/响应数据（仅在debug模式下显示） */}
                      {logEntry.debug_mode && (
                        <>
                          {logEntry.server_request_headers && (
                            <div>
                              <label className="text-sm font-medium text-muted-foreground">代理请求Headers</label>
                              <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto mt-1">
                                <code>{formatJson(logEntry.server_request_headers)}</code>
                              </pre>
                            </div>
                          )}

                          {logEntry.server_request_body && (
                            <div>
                              <label className="text-sm font-medium text-muted-foreground">代理请求Body</label>
                              <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto max-h-40 mt-1">
                                <code>{formatJson(logEntry.server_request_body)}</code>
                              </pre>
                            </div>
                          )}
                        </>
                      )}
                    </CardContent>
                  </Card>
                </div>
              </ScrollArea>
            </TabsContent>
          </Tabs>
        </div>
      </DialogContent>
    </Dialog>
  );
};

export default ProxyLogDetailDialog;