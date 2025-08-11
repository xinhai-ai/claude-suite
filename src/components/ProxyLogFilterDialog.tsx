// src/components/ProxyLogFilterDialog.tsx - 代理日志过滤对话框

import React, { useState, useEffect } from 'react';
import {
  Filter,
  X,
  Calendar,
  Clock,
  CheckCircle,
  Server,
  Code
} from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Dialog, DialogContent, DialogHeader, DialogTitle, DialogFooter } from '@/components/ui/dialog';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import type { ProxyLogFilter, ProxyConfig } from '@/types/proxy';
import { proxyApi } from '@/lib/proxyApi';

interface ProxyLogFilterDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  filter: ProxyLogFilter;
  onFilterChange: (filter: Partial<ProxyLogFilter>) => void;
  onClearFilter: () => void;
  config?: ProxyConfig;
}

const ProxyLogFilterDialog: React.FC<ProxyLogFilterDialogProps> = ({
  open,
  onOpenChange,
  filter,
  onFilterChange,
  onClearFilter,
  config
}) => {
  const [localFilter, setLocalFilter] = useState<ProxyLogFilter>({});
  const [availableModels, setAvailableModels] = useState<string[]>([]);

  useEffect(() => {
    setLocalFilter(filter);
  }, [filter, open]);

  // 加载可用模型列表
  useEffect(() => {
    const loadAvailableModels = async () => {
      try {
        const models = await proxyApi.getAvailableModels();
        setAvailableModels(models);
      } catch (error) {
        console.error('Failed to load available models:', error);
        setAvailableModels([]);
      }
    };

    if (open) {
      loadAvailableModels();
    }
  }, [open]);

  const updateLocalFilter = (updates: Partial<ProxyLogFilter>) => {
    setLocalFilter(prev => ({ ...prev, ...updates }));
  };

  const handleApply = () => {
    onFilterChange(localFilter);
    onOpenChange(false);
  };

  const handleClear = () => {
    setLocalFilter({});
    onClearFilter();
    onOpenChange(false);
  };

  const getActiveFilterCount = () => {
    return Object.keys(filter).filter(key => {
      const value = filter[key as keyof ProxyLogFilter];
      return value !== undefined && value !== '' && value !== null;
    }).length;
  };

  const timeRangeOptions = [
    { value: '1h', label: '最近1小时' },
    { value: '6h', label: '最近6小时' },
    { value: '24h', label: '最近24小时' },
    { value: '3d', label: '最近3天' },
    { value: '7d', label: '最近7天' },
    { value: '30d', label: '最近30天' },
  ];

  const methodOptions = ['GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'HEAD', 'OPTIONS'];

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-4xl max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Filter className="w-5 h-5" />
            日志过滤器
            {getActiveFilterCount() > 0 && (
              <Badge variant="secondary" className="ml-2">
                {getActiveFilterCount()} 个条件
              </Badge>
            )}
          </DialogTitle>
        </DialogHeader>

        <div className="space-y-6">
          {/* 时间范围过滤 */}
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <Calendar className="w-4 h-4" />
                <Label className="font-medium">时间范围</Label>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                <div>
                  <Label className="text-sm text-muted-foreground">预设范围</Label>
                  <Select 
                    value={localFilter.time_range || ''} 
                    onValueChange={(value) => updateLocalFilter({ time_range: value })}
                  >
                    <SelectTrigger>
                      <SelectValue placeholder="选择时间范围" />
                    </SelectTrigger>
                    <SelectContent>
                      {timeRangeOptions.map(option => (
                        <SelectItem key={option.value} value={option.value}>
                          {option.label}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">开始时间</Label>
                  <Input
                    type="datetime-local"
                    value={localFilter.start_time || ''}
                    onChange={(e) => updateLocalFilter({ start_time: e.target.value })}
                  />
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">结束时间</Label>
                  <Input
                    type="datetime-local"
                    value={localFilter.end_time || ''}
                    onChange={(e) => updateLocalFilter({ end_time: e.target.value })}
                  />
                </div>
              </div>
            </CardContent>
          </Card>

          {/* 状态码过滤 */}
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <CheckCircle className="w-4 h-4" />
                <Label className="font-medium">状态码</Label>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
                <div>
                  <Label className="text-sm text-muted-foreground">具体状态码</Label>
                  <Input
                    type="number"
                    placeholder="如: 200"
                    value={localFilter.status_code || ''}
                    onChange={(e) => updateLocalFilter({ 
                      status_code: e.target.value ? parseInt(e.target.value) : undefined 
                    })}
                  />
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">最小状态码</Label>
                  <Input
                    type="number"
                    placeholder="如: 200"
                    value={localFilter.status_code_min || ''}
                    onChange={(e) => updateLocalFilter({ 
                      status_code_min: e.target.value ? parseInt(e.target.value) : undefined 
                    })}
                  />
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">最大状态码</Label>
                  <Input
                    type="number"
                    placeholder="如: 299"
                    value={localFilter.status_code_max || ''}
                    onChange={(e) => updateLocalFilter({ 
                      status_code_max: e.target.value ? parseInt(e.target.value) : undefined 
                    })}
                  />
                </div>
                <div className="flex items-center space-x-2">
                  <Switch
                    checked={localFilter.success_only || false}
                    onCheckedChange={(checked) => updateLocalFilter({ success_only: checked || undefined })}
                  />
                  <Label className="text-sm">仅成功请求</Label>
                </div>
              </div>
            </CardContent>
          </Card>

          {/* 端点和方法过滤 */}
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <Server className="w-4 h-4" />
                <Label className="font-medium">端点和方法</Label>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                <div>
                  <Label className="text-sm text-muted-foreground">端点</Label>
                  <Select 
                    value={localFilter.endpoint_id || 'all'} 
                    onValueChange={(value) => updateLocalFilter({ endpoint_id: value === 'all' ? undefined : value })}
                  >
                    <SelectTrigger>
                      <SelectValue placeholder="选择端点" />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="all">全部端点</SelectItem>
                      {config?.endpoints?.map(endpoint => (
                        <SelectItem key={endpoint.id} value={endpoint.id}>
                          {endpoint.name}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">HTTP方法</Label>
                  <Select 
                    value={localFilter.method || 'all'} 
                    onValueChange={(value) => updateLocalFilter({ method: value === 'all' ? undefined : value })}
                  >
                    <SelectTrigger>
                      <SelectValue placeholder="选择方法" />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="all">全部方法</SelectItem>
                      {methodOptions.map(method => (
                        <SelectItem key={method} value={method}>
                          {method}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
              </div>
            </CardContent>
          </Card>

          {/* 模型过滤 */}
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <Code className="w-4 h-4" />
                <Label className="font-medium">模型过滤</Label>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div>
                  <Label className="text-sm text-muted-foreground">包含模型</Label>
                  <Input
                    placeholder="如: claude-3-sonnet"
                    value={localFilter.model || ''}
                    onChange={(e) => updateLocalFilter({ model: e.target.value || undefined })}
                  />
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">排除模型</Label>
                  <Select 
                    value={localFilter.exclude_model || 'none'} 
                    onValueChange={(value) => updateLocalFilter({ exclude_model: value === 'none' ? undefined : value })}
                  >
                    <SelectTrigger>
                      <SelectValue placeholder="选择要排除的模型" />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="none">不排除任何模型</SelectItem>
                      {availableModels.map(model => (
                        <SelectItem key={model} value={model}>
                          {model}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
              </div>
            </CardContent>
          </Card>

          {/* 性能过滤 */}
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <Clock className="w-4 h-4" />
                <Label className="font-medium">性能指标</Label>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
                <div>
                  <Label className="text-sm text-muted-foreground">最小耗时 (ms)</Label>
                  <Input
                    type="number"
                    placeholder="如: 1000"
                    value={localFilter.min_duration || ''}
                    onChange={(e) => updateLocalFilter({ 
                      min_duration: e.target.value ? parseInt(e.target.value) : undefined 
                    })}
                  />
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">最大耗时 (ms)</Label>
                  <Input
                    type="number"
                    placeholder="如: 5000"
                    value={localFilter.max_duration || ''}
                    onChange={(e) => updateLocalFilter({ 
                      max_duration: e.target.value ? parseInt(e.target.value) : undefined 
                    })}
                  />
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">最小重试次数</Label>
                  <Input
                    type="number"
                    placeholder="如: 1"
                    value={localFilter.retry_count_min || ''}
                    onChange={(e) => updateLocalFilter({ 
                      retry_count_min: e.target.value ? parseInt(e.target.value) : undefined 
                    })}
                  />
                </div>
                <div>
                  <Label className="text-sm text-muted-foreground">最大重试次数</Label>
                  <Input
                    type="number"
                    placeholder="如: 3"
                    value={localFilter.retry_count_max || ''}
                    onChange={(e) => updateLocalFilter({ 
                      retry_count_max: e.target.value ? parseInt(e.target.value) : undefined 
                    })}
                  />
                </div>
              </div>
            </CardContent>
          </Card>

          {/* 其他过滤条件 */}
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <Code className="w-4 h-4" />
                <Label className="font-medium">其他条件</Label>
              </div>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
                <div className="space-y-4">
                  <div className="flex items-center space-x-2">
                    <Switch
                      checked={localFilter.is_stream || false}
                      onCheckedChange={(checked) => updateLocalFilter({ is_stream: checked || undefined })}
                    />
                    <Label className="text-sm">仅流式请求</Label>
                  </div>
                  <div className="flex items-center space-x-2">
                    <Switch
                      checked={localFilter.has_errors || false}
                      onCheckedChange={(checked) => updateLocalFilter({ has_errors: checked || undefined })}
                    />
                    <Label className="text-sm">仅包含错误</Label>
                  </div>
                </div>
                <div className="space-y-4">
                  <div className="flex items-center space-x-2">
                    <Switch
                      checked={localFilter.debug_mode_only || false}
                      onCheckedChange={(checked) => updateLocalFilter({ debug_mode_only: checked || undefined })}
                    />
                    <Label className="text-sm">仅Debug模式</Label>
                  </div>
                </div>
              </div>
            </CardContent>
          </Card>
        </div>

        <DialogFooter className="flex justify-between">
          <Button variant="outline" onClick={handleClear}>
            <X className="w-4 h-4 mr-2" />
            清除所有
          </Button>
          <div className="flex gap-2">
            <Button variant="ghost" onClick={() => onOpenChange(false)}>
              取消
            </Button>
            <Button onClick={handleApply}>
              <Filter className="w-4 h-4 mr-2" />
              应用过滤器
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
};

export default ProxyLogFilterDialog;