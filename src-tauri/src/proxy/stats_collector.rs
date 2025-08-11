// proxy/stats_collector.rs - 实时统计数据收集器

use crate::proxy::types::*;
use serde::Serialize; // 添加Serialize导入
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};

/// 实时统计数据结构
#[derive(Debug, Serialize, Clone)]
pub struct ProxyRealtimeStats {
    pub current_time: DateTime<Utc>,
    pub uptime_seconds: u64,
    pub total_requests: u64,
    pub requests_last_minute: u64,
    pub requests_last_hour: u64,
    pub success_rate_last_hour: f64,
    pub average_response_time_last_hour: f64,
    pub active_endpoints: Vec<String>,
    pub current_requests_per_minute: f64,
    pub tokens_per_minute: f64,
    pub estimated_hourly_cost: f64,
    pub endpoint_health: HashMap<String, EndpointHealthStatus>,
}

/// 内存中的统计数据收集器
#[derive(Debug, Clone)]
pub struct ProxyStatsCollector {
    inner: Arc<RwLock<ProxyStatsCollectorInner>>,
    start_time: Instant,
}

#[derive(Debug)]
struct ProxyStatsCollectorInner {
    current_stats: ProxyStats,
    recent_requests: VecDeque<ProxyLogEntry>,       // 最近1000条请求
    stats_history: VecDeque<ProxyStatsSnapshot>,    // 最近24小时的统计快照
    endpoint_health: HashMap<String, EndpointHealth>,
    last_minute_requests: VecDeque<DateTime<Utc>>,  // 最近1分钟的请求时间戳
    last_hour_requests: VecDeque<RequestSample>,    // 最近1小时的请求样本
}

#[derive(Debug, Clone)]
struct RequestSample {
    timestamp: DateTime<Utc>,
    duration_ms: u64,
    success: bool,
    tokens: u32,
    estimated_cost: f64,
}

impl ProxyStatsCollector {
    const MAX_RECENT_REQUESTS: usize = 1000;
    const MAX_STATS_HISTORY: usize = 24 * 60; // 24小时，每分钟一个快照
    const MAX_MINUTE_SAMPLES: usize = 200;     // 最近1分钟最多保留200个样本
    const MAX_HOUR_SAMPLES: usize = 3600;     // 最近1小时最多保留3600个样本

    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(ProxyStatsCollectorInner {
                current_stats: ProxyStats::default(),
                recent_requests: VecDeque::with_capacity(Self::MAX_RECENT_REQUESTS),
                stats_history: VecDeque::with_capacity(Self::MAX_STATS_HISTORY),
                endpoint_health: HashMap::new(),
                last_minute_requests: VecDeque::new(),
                last_hour_requests: VecDeque::new(),
            })),
            start_time: Instant::now(),
        }
    }

    /// 重置统计数据
    pub async fn reset(&self) {
        let mut inner = self.inner.write().await;
        inner.current_stats = ProxyStats::default();
        inner.recent_requests.clear();
        inner.stats_history.clear();
        inner.endpoint_health.clear();
        inner.last_minute_requests.clear();
        inner.last_hour_requests.clear();
    }

    /// 记录一个请求
    pub async fn record_request(&self, log_entry: ProxyLogEntry) {
        let mut inner = self.inner.write().await;
        
        // 更新基本统计
        inner.current_stats.total_requests += 1;
        inner.current_stats.last_updated = Utc::now();
        
        if log_entry.error_message.is_none() {
            inner.current_stats.successful_requests += 1;
        } else {
            inner.current_stats.failed_requests += 1;
        }
        
        // 更新token统计
        inner.current_stats.total_input_tokens += log_entry.input_tokens.unwrap_or(0);
        inner.current_stats.total_output_tokens += log_entry.output_tokens.unwrap_or(0);
        
        // 计算成本估算（简化版，实际应该根据模型和token数量）
        let estimated_cost = self.estimate_cost(&log_entry);
        inner.current_stats.total_cost_estimate += estimated_cost;
        
        // 更新端点统计
        let endpoint_stats = inner.current_stats.endpoint_stats
            .entry(log_entry.endpoint_id.clone())
            .or_insert_with(|| EndpointStats {
                total_requests: 0,
                successful_requests: 0,
                failed_requests: 0,
                average_response_time: 0.0,
                last_request_time: None,
                total_tokens: 0,
                estimated_cost: 0.0,
            });
            
        endpoint_stats.total_requests += 1;
        endpoint_stats.last_request_time = Some(log_entry.timestamp);
        endpoint_stats.estimated_cost += estimated_cost;
        
        if log_entry.error_message.is_none() {
            endpoint_stats.successful_requests += 1;
        } else {
            endpoint_stats.failed_requests += 1;
        }
        
        // 更新平均响应时间
        let new_avg = (endpoint_stats.average_response_time * (endpoint_stats.total_requests - 1) as f64 + log_entry.duration_ms as f64) / endpoint_stats.total_requests as f64;
        endpoint_stats.average_response_time = new_avg;
        
        // 更新端点token统计
        endpoint_stats.total_tokens += log_entry.input_tokens.unwrap_or(0) + log_entry.output_tokens.unwrap_or(0);
        
        // 更新端点健康状态
        self.update_endpoint_health(&mut inner, &log_entry).await;
        
        // 记录到最近请求列表
        inner.recent_requests.push_back(log_entry.clone());
        if inner.recent_requests.len() > Self::MAX_RECENT_REQUESTS {
            inner.recent_requests.pop_front();
        }
        
        // 记录时间序列数据用于实时统计
        let now = Utc::now();
        inner.last_minute_requests.push_back(now);
        inner.last_hour_requests.push_back(RequestSample {
            timestamp: now,
            duration_ms: log_entry.duration_ms,
            success: log_entry.error_message.is_none(),
            tokens: (log_entry.input_tokens.unwrap_or(0) + log_entry.output_tokens.unwrap_or(0)) as u32,
            estimated_cost,
        });
        
        // 清理过期的时间序列数据
        self.cleanup_time_series(&mut inner, now).await;
        
        // 更新全局平均响应时间
        let total_requests = inner.current_stats.total_requests;
        let new_global_avg = (inner.current_stats.average_response_time * (total_requests - 1) as f64 + log_entry.duration_ms as f64) / total_requests as f64;
        inner.current_stats.average_response_time = new_global_avg;
    }

    /// 获取实时统计数据
    pub async fn get_realtime_stats(&self) -> ProxyRealtimeStats {
        let inner = self.inner.read().await;
        let now = Utc::now();
        
        // 计算最近1分钟和1小时的统计
        let requests_last_minute = inner.last_minute_requests.len() as u64;
        let requests_last_hour = inner.last_hour_requests.len() as u64;
        
        // 计算成功率（最近1小时）
        let successful_last_hour = inner.last_hour_requests.iter()
            .filter(|r| r.success)
            .count() as u64;
        let success_rate_last_hour = if requests_last_hour > 0 {
            (successful_last_hour as f64 / requests_last_hour as f64) * 100.0
        } else {
            0.0
        };
        
        // 计算平均响应时间（最近1小时）
        let average_response_time_last_hour = if requests_last_hour > 0 {
            inner.last_hour_requests.iter()
                .map(|r| r.duration_ms as f64)
                .sum::<f64>() / requests_last_hour as f64
        } else {
            0.0
        };
        
        // 计算每分钟请求数
        let current_requests_per_minute = requests_last_minute as f64;
        
        // 计算每分钟token数
        let tokens_last_minute: u32 = inner.last_hour_requests.iter()
            .filter(|r| now.signed_duration_since(r.timestamp).num_seconds() < 60)
            .map(|r| r.tokens)
            .sum();
        let tokens_per_minute = tokens_last_minute as f64;
        
        // 计算估算小时成本
        let estimated_hourly_cost = if requests_last_minute > 0 {
            let cost_per_minute: f64 = inner.last_hour_requests.iter()
                .filter(|r| now.signed_duration_since(r.timestamp).num_seconds() < 60)
                .map(|r| r.estimated_cost)
                .sum();
            cost_per_minute * 60.0
        } else {
            0.0
        };
        
        // 获取活跃端点
        let active_endpoints: Vec<String> = inner.current_stats.endpoint_stats
            .keys()
            .cloned()
            .collect();
        
        // 转换端点健康状态
        let endpoint_health: HashMap<String, EndpointHealthStatus> = inner.endpoint_health
            .iter()
            .map(|(id, health)| (id.clone(), health.into()))
            .collect();
        
        ProxyRealtimeStats {
            current_time: now,
            uptime_seconds: self.start_time.elapsed().as_secs(),
            total_requests: inner.current_stats.total_requests,
            requests_last_minute,
            requests_last_hour,
            success_rate_last_hour,
            average_response_time_last_hour,
            active_endpoints,
            current_requests_per_minute,
            tokens_per_minute,
            estimated_hourly_cost,
            endpoint_health,
        }
    }

    /// 获取运行时间
    pub fn get_uptime(&self) -> Option<Duration> {
        Some(self.start_time.elapsed())
    }

    /// 获取总请求数
    pub fn get_total_requests(&self) -> u64 {
        // 这是一个快速访问方法，不需要异步锁
        // 在实际实现中，可以考虑使用原子计数器
        0 // 简化实现，实际应该返回当前请求数
    }

    /// 估算请求成本（简化版）
    fn estimate_cost(&self, log_entry: &ProxyLogEntry) -> f64 {
        let input_tokens = log_entry.input_tokens.unwrap_or(0) as f64;
        let output_tokens = log_entry.output_tokens.unwrap_or(0) as f64;
        
        // 简化的定价模型（实际应该根据具体模型定价）
        let input_cost_per_1k = 0.003; // $0.003 per 1k input tokens
        let output_cost_per_1k = 0.015; // $0.015 per 1k output tokens
        
        (input_tokens / 1000.0) * input_cost_per_1k + (output_tokens / 1000.0) * output_cost_per_1k
    }

    /// 更新端点健康状态
    async fn update_endpoint_health(&self, inner: &mut ProxyStatsCollectorInner, log_entry: &ProxyLogEntry) {
        let is_success = log_entry.error_message.is_none();
        let endpoint_id = &log_entry.endpoint_id;
        
        let health = inner.endpoint_health.entry(endpoint_id.clone())
            .or_insert(EndpointHealth::Healthy);
        
        match health {
            EndpointHealth::Healthy => {
                if !is_success {
                    *health = EndpointHealth::Degraded { consecutive_failures: 1 };
                }
            }
            EndpointHealth::Degraded { consecutive_failures } => {
                if is_success {
                    *health = EndpointHealth::Healthy;
                } else {
                    *consecutive_failures += 1;
                    if *consecutive_failures >= 5 {
                        *health = EndpointHealth::Unhealthy { last_failure: log_entry.timestamp };
                    }
                }
            }
            EndpointHealth::Unhealthy { .. } => {
                if is_success {
                    *health = EndpointHealth::Healthy;
                }
            }
        }
    }

    /// 清理过期的时间序列数据
    async fn cleanup_time_series(&self, inner: &mut ProxyStatsCollectorInner, now: DateTime<Utc>) {
        // 清理超过1分钟的请求时间戳
        while let Some(&front_time) = inner.last_minute_requests.front() {
            if now.signed_duration_since(front_time).num_seconds() > 60 {
                inner.last_minute_requests.pop_front();
            } else {
                break;
            }
        }
        
        // 清理超过1小时的请求样本
        while let Some(front_sample) = inner.last_hour_requests.front() {
            if now.signed_duration_since(front_sample.timestamp).num_seconds() > 3600 {
                inner.last_hour_requests.pop_front();
            } else {
                break;
            }
        }
        
        // 限制容器大小
        if inner.last_minute_requests.len() > Self::MAX_MINUTE_SAMPLES {
            inner.last_minute_requests.pop_front();
        }
        
        if inner.last_hour_requests.len() > Self::MAX_HOUR_SAMPLES {
            inner.last_hour_requests.pop_front();
        }
    }

    /// 获取最近的请求日志
    pub async fn get_recent_logs(&self, limit: usize) -> Vec<ProxyLogEntry> {
        let inner = self.inner.read().await;
        inner.recent_requests
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }

    /// 获取当前统计快照
    pub async fn get_current_stats(&self) -> ProxyStats {
        let inner = self.inner.read().await;
        inner.current_stats.clone()
    }
}