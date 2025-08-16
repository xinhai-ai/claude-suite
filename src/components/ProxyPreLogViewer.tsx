// src/components/ProxyPreLogViewer.tsx - 预日志实时显示组件

import React, { useState, useEffect } from 'react';
import { 
  Clock, 
  Activity, 
  AlertCircle, 
  CheckCircle, 
  XCircle, 
  Loader2,
  RefreshCw,
  Eye,
  Trash2,
  Zap
} from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { proxyApi } from '@/lib/proxyApi';
import { cn } from '@/lib/utils';
import type { PreLogEntry, RequestStatus } from '@/types/proxy';

interface ProxyPreLogViewerProps {
  className?: string;
}

const ProxyPreLogViewer: React.FC<ProxyPreLogViewerProps> = ({ className }) => {
  const [preLogs, setPreLogs] = useState<PreLogEntry[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [refreshInterval, setRefreshInterval] = useState<NodeJS.Timeout | null>(null);
  const [lastUpdated, setLastUpdated] = useState<Date>(new Date());

  // 获取请求状态的显示文本
  const getStatusDisplay = (status: RequestStatus): { text: string; color: string; icon: React.ReactNode } => {
    console.log(status);
    if (status === 'Received') {
      return { 
        text: '已接收', 
        color: 'bg-blue-100 text-blue-700 dark:bg-blue-900 dark:text-blue-300',
        icon: <Clock className="w-3 h-3" />
      };
    } else if (status === 'Completed') {
      return { 
        text: '已完成', 
        color: 'bg-green-100 text-green-700 dark:bg-green-900 dark:text-green-300',
        icon: <CheckCircle className="w-3 h-3" />
      };
    } else if (typeof status === 'object') {
      
      if ('Connecting' in status) {
        return { 
          text: `连接中 (${status.Connecting.endpoint_name}, 第${status.Connecting.attempt}次)`, 
          color: 'bg-yellow-100 text-yellow-700 dark:bg-yellow-900 dark:text-yellow-300',
          icon: <Loader2 className="w-3 h-3 animate-spin" />
        };
      } else if ('WaitingResponse' in status) {
        return { 
          text: `等待响应 (${status.WaitingResponse.endpoint_name}, 第${status.WaitingResponse.attempt}次)`, 
          color: 'bg-orange-100 text-orange-700 dark:bg-orange-900 dark:text-orange-300',
          icon: <Activity className="w-3 h-3" />
        };
      } else if ('Streaming' in status) {
        const { endpoint_name, bytes_sent, estimated_total } = status.Streaming;
        const progressText = estimated_total ? ` (${bytes_sent}/${estimated_total} bytes)` : ` (${bytes_sent} bytes)`;
        return { 
          text: `正在流式请求 (${endpoint_name}${progressText})`, 
          color: 'bg-purple-100 text-purple-700 dark:bg-purple-900 dark:text-purple-300',
          icon: <Zap className="w-3 h-3 animate-pulse" />
        };
      } else if ('StreamingCompleted' in status) {
        const { endpoint_name, total_bytes, duration_ms } = status.StreamingCompleted;
        return { 
          text: `流式完成 (${endpoint_name}, ${total_bytes} bytes, ${duration_ms}ms)`, 
          color: 'bg-green-100 text-green-700 dark:bg-green-900 dark:text-green-300',
          icon: <CheckCircle className="w-3 h-3" />
        };
      } else if ('Failed' in status) {
        return { 
          text: `失败: ${status.Failed.error}`, 
          color: 'bg-red-100 text-red-700 dark:bg-red-900 dark:text-red-300',
          icon: <XCircle className="w-3 h-3" />
        };
      }
    }
    
    return { 
      text: '未知状态', 
      color: 'bg-gray-100 text-gray-700 dark:bg-gray-800 dark:text-gray-300',
      icon: <AlertCircle className="w-3 h-3" />
    };
  };

  // 获取预日志数据
  const fetchPreLogs = async () => {
    try {
      const logs = await proxyApi.getPreLogs();
      setPreLogs(logs);
      setLastUpdated(new Date());
    } catch (error) {
      console.error('获取预日志失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  // 手动刷新
  const handleRefresh = () => {
    setIsLoading(true);
    fetchPreLogs();
  };

  // 清理旧的预日志
  const handleCleanupOldLogs = async () => {
    try {
      const cleanedCount = await proxyApi.cleanupOldPreLogs(24); // 清理24小时前的预日志
      console.log(`已清理 ${cleanedCount} 条旧预日志`);
      fetchPreLogs(); // 重新获取数据
    } catch (error) {
      console.error('清理预日志失败:', error);
    }
  };

  // 格式化时间
  const formatTimestamp = (timestamp: string) => {
    return new Date(timestamp).toLocaleString('zh-CN');
  };

  // 初始化和自动刷新逻辑
  useEffect(() => {
    fetchPreLogs();
    
    if (autoRefresh) {
      const interval = setInterval(fetchPreLogs, 2000); // 每2秒刷新
      setRefreshInterval(interval);
      return () => clearInterval(interval);
    } else {
      if (refreshInterval) {
        clearInterval(refreshInterval);
        setRefreshInterval(null);
      }
    }
  }, [autoRefresh]);

  // 清理定时器
  useEffect(() => {
    return () => {
      if (refreshInterval) {
        clearInterval(refreshInterval);
      }
    };
  }, [refreshInterval]);

  return (
    <Card className={cn("w-full", className)}>
      <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-4">
        <div>
          <CardTitle className="flex items-center gap-2">
            <Zap className="w-5 h-5 text-blue-600" />
            实时请求状态
          </CardTitle>
          <p className="text-sm text-muted-foreground mt-1">
            显示当前正在处理的请求及其状态
          </p>
        </div>
        
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-2 text-sm text-muted-foreground">
            <Switch
              checked={autoRefresh}
              onCheckedChange={setAutoRefresh}
            />
            <span>自动刷新</span>
          </div>
          
          <Button
            variant="outline"
            size="sm"
            onClick={handleRefresh}
            disabled={isLoading}
          >
            <RefreshCw className={cn("w-4 h-4", isLoading && "animate-spin")} />
          </Button>
          
          <Button
            variant="outline"
            size="sm"
            onClick={handleCleanupOldLogs}
          >
            <Trash2 className="w-4 h-4" />
          </Button>
        </div>
      </CardHeader>
      
      <CardContent>
        <div className="mb-4 flex justify-between items-center">
          <div className="text-sm text-muted-foreground">
            共 {preLogs.length} 个活跃请求
          </div>
          <div className="text-sm text-muted-foreground">
            最后更新: {formatTimestamp(lastUpdated.toISOString())}
          </div>
        </div>

        {isLoading && preLogs.length === 0 ? (
          <div className="flex items-center justify-center py-8">
            <Loader2 className="w-6 h-6 animate-spin text-muted-foreground" />
            <span className="ml-2 text-muted-foreground">加载中...</span>
          </div>
        ) : preLogs.length === 0 ? (
          <div className="flex items-center justify-center py-8 text-muted-foreground">
            <Activity className="w-6 h-6 mr-2" />
            当前没有活跃的请求
          </div>
        ) : (
          <div className="rounded-md border">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="w-[140px]">时间</TableHead>
                  <TableHead>请求ID</TableHead>
                  <TableHead>方法</TableHead>
                  <TableHead>路径</TableHead>
                  <TableHead>模型</TableHead>
                  <TableHead className="w-[120px]">类型</TableHead>
                  <TableHead className="min-w-[200px]">状态</TableHead>
                  <TableHead className="w-[80px]">操作</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {preLogs.map((log) => {
                  const statusDisplay = getStatusDisplay(log.status);
                  
                  return (
                    <TableRow key={log.request_id}>
                      <TableCell className="text-sm">
                        {formatTimestamp(log.timestamp)}
                      </TableCell>
                      
                      <TableCell className="font-mono text-sm">
                        {log.request_id.substring(0, 8)}...
                      </TableCell>
                      
                      <TableCell>
                        <Badge variant="secondary" className="text-xs">
                          {log.method}
                        </Badge>
                      </TableCell>
                      
                      <TableCell className="text-sm">
                        {log.path}
                      </TableCell>
                      
                      <TableCell className="text-sm">
                        {log.model || '-'}
                      </TableCell>
                      
                      <TableCell>
                        <Badge variant={log.is_stream ? "default" : "secondary"} className="text-xs">
                          {log.is_stream ? '流式' : '非流式'}
                        </Badge>
                      </TableCell>
                      
                      <TableCell>
                        <Badge className={cn("text-xs flex items-center gap-1", statusDisplay.color)}>
                          {statusDisplay.icon}
                          {statusDisplay.text}
                        </Badge>
                      </TableCell>
                      
                      <TableCell>
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-8 w-8 p-0"
                          onClick={() => {
                            // TODO: 显示详细信息
                            console.log('查看详情:', log);
                          }}
                        >
                          <Eye className="w-4 h-4" />
                        </Button>
                      </TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
          </div>
        )}
      </CardContent>
    </Card>
  );
};

export default ProxyPreLogViewer;