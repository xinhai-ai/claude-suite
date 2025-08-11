// src/components/ProxyLogDetailPage.tsx - 代理日志详情页面

import React, { useState } from 'react';
import {
  ArrowLeft,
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
  Globe,
  Activity,
  Server,
} from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import type { ProxyLogEntry, RetryDetail } from '@/types/proxy';

interface ProxyLogDetailPageProps {
  logEntry: ProxyLogEntry;
  onBack: () => void;
}

const ProxyLogDetailPage: React.FC<ProxyLogDetailPageProps> = ({
  logEntry,
  onBack,
}) => {
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState('overview');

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
    <div className="min-h-screen bg-background">
      {/* 固定的顶部导航 */}
      <div className="sticky top-0 z-10 bg-background/95 backdrop-blur supports-[backdrop-filter]:bg-background/60 border-b">
        <div className="max-w-7xl mx-auto px-6 py-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-3">
              <Button variant="ghost" size="sm" onClick={onBack}>
                <ArrowLeft className="h-4 w-4" />
              </Button>
              <div>
                <h1 className="text-2xl font-bold flex items-center gap-2">
                  <FileText className="w-6 h-6" />
                  请求详情
                </h1>
                <p className="text-sm text-muted-foreground">
                  {logEntry.request_id} • {new Date(logEntry.timestamp).toLocaleString()}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-2">
              {getStatusIcon(logEntry.status_code)}
              <Badge className={getStatusColor(logEntry.status_code)}>
                {logEntry.status_code}
              </Badge>
            </div>
          </div>
        </div>
      </div>

      {/* 可滚动的主体内容 */}
      <div className="max-w-7xl mx-auto px-6 py-6">
        <Tabs value={activeTab} onValueChange={setActiveTab} className="space-y-6">
          {/* 标签页导航 */}
          <div className="sticky top-20 z-10 bg-background/95 backdrop-blur supports-[backdrop-filter]:bg-background/60 pb-2">
            <TabsList className="grid w-full grid-cols-5">
              <TabsTrigger value="overview">概览</TabsTrigger>
              <TabsTrigger value="request">请求详情</TabsTrigger>
              <TabsTrigger value="response">响应详情</TabsTrigger>
              <TabsTrigger value="retry">重试记录</TabsTrigger>
              <TabsTrigger value="debug">调试信息</TabsTrigger>
            </TabsList>
          </div>

          {/* 概览标签页 */}
          <TabsContent value="overview" className="space-y-6">
            {/* 基本信息 */}
            <Card>
              <CardHeader>
                <CardTitle className="flex items-center gap-2">
                  <Hash className="w-4 h-4" />
                  基本信息
                </CardTitle>
              </CardHeader>
              <CardContent className="space-y-6">
                <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
                  <div className="space-y-4">
                    <div>
                      <label className="text-sm font-medium text-muted-foreground">请求ID</label>
                      <div className="flex items-center gap-2 mt-1">
                        <code className="font-mono text-sm bg-muted px-3 py-2 rounded-md flex-1">
                          {logEntry.request_id}
                        </code>
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => copyToClipboard(logEntry.request_id, 'request_id')}
                        >
                          {copiedField === 'request_id' ? (
                            <CheckCircle className="w-4 h-4 text-green-500" />
                          ) : (
                            <Copy className="w-4 h-4" />
                          )}
                        </Button>
                      </div>
                    </div>
                    
                    <div>
                      <label className="text-sm font-medium text-muted-foreground">端点</label>
                      <div className="flex items-center gap-2 mt-1">
                        <Target className="w-4 h-4 text-blue-500" />
                        <span className="font-medium">{logEntry.endpoint_name}</span>
                      </div>
                    </div>

                    <div>
                      <label className="text-sm font-medium text-muted-foreground">客户端IP</label>
                      <div className="flex items-center gap-2 mt-1">
                        <User className="w-4 h-4 text-gray-500" />
                        <span className="font-mono">{logEntry.client_ip}</span>
                      </div>
                    </div>
                  </div>

                  <div className="space-y-4">
                    <div>
                      <label className="text-sm font-medium text-muted-foreground">请求方法与路径</label>
                      <div className="flex items-center gap-2 mt-1">
                        <Badge variant="outline">{logEntry.method}</Badge>
                        <code className="text-sm flex-1">{logEntry.path}</code>
                      </div>
                    </div>

                    <div>
                      <label className="text-sm font-medium text-muted-foreground">请求类型</label>
                      <div className="mt-1">
                        <Badge variant={logEntry.is_stream ? "default" : "secondary"}>
                          {logEntry.is_stream ? "流式请求" : "普通请求"}
                        </Badge>
                      </div>
                    </div>

                    <div>
                      <label className="text-sm font-medium text-muted-foreground">网络代理</label>
                      <div className="mt-1">
                        <span className="text-sm">{logEntry.network_proxy_type || '直连'}</span>
                      </div>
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
                  <div className="text-center p-4 bg-muted/50 rounded-lg">
                    <Timer className="w-6 h-6 mx-auto mb-2 text-blue-500" />
                    <div className="text-2xl font-bold">{logEntry.duration_ms}ms</div>
                    <div className="text-sm text-muted-foreground">响应时间</div>
                  </div>
                  
                  <div className="text-center p-4 bg-muted/50 rounded-lg">
                    <Database className="w-6 h-6 mx-auto mb-2 text-green-500" />
                    <div className="text-2xl font-bold">
                      {((logEntry.request_size || 0) / 1024).toFixed(1)}KB
                    </div>
                    <div className="text-sm text-muted-foreground">请求大小</div>
                  </div>
                  
                  <div className="text-center p-4 bg-muted/50 rounded-lg">
                    <Database className="w-6 h-6 mx-auto mb-2 text-orange-500" />
                    <div className="text-2xl font-bold">
                      {((logEntry.response_size || 0) / 1024).toFixed(1)}KB
                    </div>
                    <div className="text-sm text-muted-foreground">响应大小</div>
                  </div>
                  
                  <div className="text-center p-4 bg-muted/50 rounded-lg">
                    <Hash className="w-6 h-6 mx-auto mb-2 text-purple-500" />
                    <div className="text-2xl font-bold">
                      {(logEntry.input_tokens || 0) + (logEntry.output_tokens || 0) + (logEntry.cache_creation_input_tokens || 0) + (logEntry.cache_read_input_tokens || 0)}
                    </div>
                    <div className="text-sm text-muted-foreground">总Token数</div>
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
                  <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
                    <div className="text-center p-4 bg-muted/50 rounded-lg">
                      <div className="text-2xl font-bold text-blue-600">
                        {(logEntry.input_tokens || 0).toLocaleString()}
                      </div>
                      <div className="text-sm text-muted-foreground">输入Token</div>
                    </div>
                    <div className="text-center p-4 bg-muted/50 rounded-lg">
                      <div className="text-2xl font-bold text-green-600">
                        {(logEntry.output_tokens || 0).toLocaleString()}
                      </div>
                      <div className="text-sm text-muted-foreground">输出Token</div>
                    </div>
                    {(logEntry.cache_creation_input_tokens || logEntry.cache_read_input_tokens) && (
                      <>
                        {logEntry.cache_creation_input_tokens && (
                          <div className="text-center p-4 bg-muted/50 rounded-lg">
                            <div className="text-2xl font-bold text-orange-600">
                              {logEntry.cache_creation_input_tokens.toLocaleString()}
                            </div>
                            <div className="text-sm text-muted-foreground">缓存创建Token</div>
                          </div>
                        )}
                        {logEntry.cache_read_input_tokens && (
                          <div className="text-center p-4 bg-muted/50 rounded-lg">
                            <div className="text-2xl font-bold text-cyan-600">
                              {logEntry.cache_read_input_tokens.toLocaleString()}
                            </div>
                            <div className="text-sm text-muted-foreground">缓存读取Token</div>
                          </div>
                        )}
                      </>
                    )}
                    <div className="text-center p-4 bg-muted/50 rounded-lg">
                      <div className="text-2xl font-bold text-purple-600">
                        {logEntry.model || '未知模型'}
                      </div>
                      <div className="text-sm text-muted-foreground">使用模型</div>
                    </div>
                    
                  </div>
                </CardContent>
              </Card>
            )}
          </TabsContent>

          {/* 请求详情标签页 */}
          <TabsContent value="request" className="space-y-6">
            {/* 客户端请求Headers */}
            {logEntry.client_request_headers && (
              <Card>
                <CardHeader>
                  <CardTitle className="flex items-center gap-2">
                    <Globe className="w-4 h-4" />
                    客户端请求Headers
                    <Button
                      variant="ghost"
                      size="sm"
                      className="ml-auto"
                      onClick={() => copyToClipboard(formatJson(logEntry.client_request_headers) || '', 'client_headers')}
                    >
                      {copiedField === 'client_headers' ? (
                        <CheckCircle className="w-4 h-4 text-green-500" />
                      ) : (
                        <Copy className="w-4 h-4" />
                      )}
                    </Button>
                  </CardTitle>
                </CardHeader>
                <CardContent>
                  <pre className="text-sm bg-muted p-4 rounded-lg overflow-x-auto max-h-96">
                    <code>{formatJson(logEntry.client_request_headers)}</code>
                  </pre>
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
                    <Button
                      variant="ghost"
                      size="sm"
                      className="ml-auto"
                      onClick={() => copyToClipboard(logEntry.client_request_body || '', 'client_body')}
                    >
                      {copiedField === 'client_body' ? (
                        <CheckCircle className="w-4 h-4 text-green-500" />
                      ) : (
                        <Copy className="w-4 h-4" />
                      )}
                    </Button>
                  </CardTitle>
                </CardHeader>
                <CardContent>
                  <pre className="text-sm bg-muted p-4 rounded-lg overflow-x-auto max-h-96">
                    <code>{formatJson(logEntry.client_request_body)}</code>
                  </pre>
                </CardContent>
              </Card>
            )}
          </TabsContent>

          {/* 响应详情标签页 */}
          <TabsContent value="response" className="space-y-6">
            {/* 服务器响应Headers */}
            {logEntry.server_response_headers && (
              <Card>
                <CardHeader>
                  <CardTitle className="flex items-center gap-2">
                    <Server className="w-4 h-4" />
                    服务器响应Headers
                    <Button
                      variant="ghost"
                      size="sm"
                      className="ml-auto"
                      onClick={() => copyToClipboard(formatJson(logEntry.server_response_headers) || '', 'server_headers')}
                    >
                      {copiedField === 'server_headers' ? (
                        <CheckCircle className="w-4 h-4 text-green-500" />
                      ) : (
                        <Copy className="w-4 h-4" />
                      )}
                    </Button>
                  </CardTitle>
                </CardHeader>
                <CardContent>
                  <pre className="text-sm bg-muted p-4 rounded-lg overflow-x-auto max-h-96">
                    <code>{formatJson(logEntry.server_response_headers)}</code>
                  </pre>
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
                    <Button
                      variant="ghost"
                      size="sm"
                      className="ml-auto"
                      onClick={() => copyToClipboard(logEntry.server_response_body || '', 'server_body')}
                    >
                      {copiedField === 'server_body' ? (
                        <CheckCircle className="w-4 h-4 text-green-500" />
                      ) : (
                        <Copy className="w-4 h-4" />
                      )}
                    </Button>
                  </CardTitle>
                </CardHeader>
                <CardContent>
                  <pre className="text-sm bg-muted p-4 rounded-lg overflow-x-auto max-h-96">
                    <code>{formatJson(logEntry.server_response_body)}</code>
                  </pre>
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
                  <div className="p-4 bg-red-50 border border-red-200 rounded-lg">
                    <p className="text-sm text-red-700">{logEntry.error_message}</p>
                  </div>
                </CardContent>
              </Card>
            )}
          </TabsContent>

          {/* 重试记录标签页 */}
          <TabsContent value="retry" className="space-y-6">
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
                  <div className="space-y-4">
                    {retryDetails.map((retry, index) => (
                      <div key={index} className="border rounded-lg p-4">
                        <div className="flex items-center justify-between mb-3">
                          <div className="flex items-center gap-3">
                            <Badge variant="outline">第 {retry.attempt} 次</Badge>
                            <span className="font-medium">{retry.endpoint_name}</span>
                          </div>
                          <div className="flex items-center gap-3">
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
                          <div className="text-sm text-red-600 bg-red-50 p-3 rounded mb-2">
                            {retry.error_message}
                          </div>
                        )}
                        <div className="text-xs text-muted-foreground">
                          {new Date(retry.timestamp).toLocaleString()}
                        </div>
                      </div>
                    ))}
                  </div>
                ) : (
                  // 即使没有重试记录，也显示第一次请求的详情
                  <div className="space-y-4">
                    <div className="border rounded-lg p-4">
                      <div className="flex items-center justify-between mb-3">
                        <div className="flex items-center gap-3">
                          <Badge variant="outline">第 1 次</Badge>
                          <span className="font-medium">{logEntry.endpoint_name}</span>
                        </div>
                        <div className="flex items-center gap-3">
                          <Badge className={getStatusColor(logEntry.status_code)}>
                            {logEntry.status_code}
                          </Badge>
                          <span className="text-sm text-muted-foreground">
                            {logEntry.duration_ms}ms
                          </span>
                        </div>
                      </div>
                      {logEntry.error_message && (
                        <div className="text-sm text-red-600 bg-red-50 p-3 rounded mb-2">
                          {logEntry.error_message}
                        </div>
                      )}
                      <div className="text-xs text-muted-foreground">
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
                  <div className="p-4 bg-muted rounded-lg">
                    <p className="text-sm">{logEntry.load_balancing_path}</p>
                  </div>
                </CardContent>
              </Card>
            )}
          </TabsContent>

          {/* 调试信息标签页 */}
          <TabsContent value="debug" className="space-y-6">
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
              <CardContent className="space-y-6">
                <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
                  <div>
                    <label className="text-sm font-medium text-muted-foreground">网络代理类型</label>
                    <p className="text-sm mt-1">{logEntry.network_proxy_type || '直连'}</p>
                  </div>
                  <div>
                    <label className="text-sm font-medium text-muted-foreground">Debug模式</label>
                    <div className="mt-1">
                      <Badge variant={logEntry.debug_mode ? "default" : "secondary"}>
                        {logEntry.debug_mode ? "启用" : "禁用"}
                      </Badge>
                    </div>
                  </div>
                </div>

                {/* 完整的请求/响应数据（仅在debug模式下显示） */}
                {logEntry.debug_mode && (
                  <div className="space-y-6">
                    {logEntry.server_request_headers && (
                      <div>
                        <div className="flex items-center justify-between mb-2">
                          <label className="text-sm font-medium text-muted-foreground">代理请求Headers</label>
                          <Button
                            variant="ghost"
                            size="sm"
                            onClick={() => copyToClipboard(formatJson(logEntry.server_request_headers) || '', 'server_req_headers')}
                          >
                            {copiedField === 'server_req_headers' ? (
                              <CheckCircle className="w-4 h-4 text-green-500" />
                            ) : (
                              <Copy className="w-4 h-4" />
                            )}
                          </Button>
                        </div>
                        <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto max-h-64">
                          <code>{formatJson(logEntry.server_request_headers)}</code>
                        </pre>
                      </div>
                    )}

                    {logEntry.server_request_body && (
                      <div>
                        <div className="flex items-center justify-between mb-2">
                          <label className="text-sm font-medium text-muted-foreground">代理请求Body</label>
                          <Button
                            variant="ghost"
                            size="sm"
                            onClick={() => copyToClipboard(logEntry.server_request_body || '', 'server_req_body')}
                          >
                            {copiedField === 'server_req_body' ? (
                              <CheckCircle className="w-4 h-4 text-green-500" />
                            ) : (
                              <Copy className="w-4 h-4" />
                            )}
                          </Button>
                        </div>
                        <pre className="text-xs bg-muted p-3 rounded-lg overflow-x-auto max-h-64">
                          <code>{formatJson(logEntry.server_request_body)}</code>
                        </pre>
                      </div>
                    )}
                  </div>
                )}
              </CardContent>
            </Card>
          </TabsContent>
        </Tabs>
      </div>
    </div>
  );
};

export default ProxyLogDetailPage;