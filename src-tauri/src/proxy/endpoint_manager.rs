// proxy/endpoint_manager.rs - 端点管理和故障转移

use crate::proxy::types::*;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};

/// 端点管理器
pub struct EndpointManager {
    /// 端点健康状态映射
    endpoint_health: Arc<RwLock<HashMap<String, EndpointHealthInfo>>>,
    /// 请求计数器（用于负载均衡）
    request_counter: Arc<RwLock<u64>>,
}

/// 端点健康信息
#[derive(Debug, Clone)]
pub struct EndpointHealthInfo {
    pub health: EndpointHealth,
    pub consecutive_failures: u32,
    pub consecutive_successes: u32,
    pub last_check: DateTime<Utc>,
    pub last_success: Option<DateTime<Utc>>,
    pub last_failure: Option<DateTime<Utc>>,
    pub response_times: Vec<u64>, // 最近的响应时间（用于健康评估）
}

impl Default for EndpointHealthInfo {
    fn default() -> Self {
        Self {
            health: EndpointHealth::Healthy,
            consecutive_failures: 0,
            consecutive_successes: 0,
            last_check: Utc::now(),
            last_success: None,
            last_failure: None,
            response_times: Vec::with_capacity(10), // 保留最近10次响应时间
        }
    }
}

impl EndpointManager {
    const MAX_CONSECUTIVE_FAILURES: u32 = 5;
    const DEGRADED_THRESHOLD: u32 = 3;
    const RECOVERY_THRESHOLD: u32 = 3;
    const RESPONSE_TIME_WINDOW: usize = 10;

    pub fn new() -> Self {
        Self {
            endpoint_health: Arc::new(RwLock::new(HashMap::new())),
            request_counter: Arc::new(RwLock::new(0)),
        }
    }

    /// 选择最佳端点（根据负载均衡策略和健康状态）
    pub async fn select_endpoint<'a>(
        &self, 
        endpoints: &'a [ProxyEndpoint], 
        strategy: &LoadBalancingStrategy
    ) -> Option<&'a ProxyEndpoint> {
        // 过滤出启用且健康的端点
        let mut healthy_endpoints = Vec::new();
        for ep in endpoints {
            if ep.enabled && self.is_endpoint_available(&ep.id).await {
                healthy_endpoints.push(ep);
            }
        }

        if healthy_endpoints.is_empty() {
            return None;
        }

        // 根据策略选择端点
        match strategy {
            LoadBalancingStrategy::Priority => {
                // 选择优先级最高（数字最小）的健康端点
                healthy_endpoints.into_iter()
                    .min_by_key(|ep| ep.priority)
            }
            LoadBalancingStrategy::RoundRobin => {
                // 轮询选择
                let mut counter = self.request_counter.write().await;
                *counter += 1;
                let index = (*counter as usize) % healthy_endpoints.len();
                healthy_endpoints.get(index).copied()
            }
            LoadBalancingStrategy::Weighted => {
                // 按权重选择
                self.select_weighted_endpoint(&healthy_endpoints).await
            }
        }
    }

    /// 根据权重选择端点
    async fn select_weighted_endpoint<'a>(&self, endpoints: &[&'a ProxyEndpoint]) -> Option<&'a ProxyEndpoint> {
        let total_weight: u32 = endpoints.iter().map(|ep| ep.weight).sum();
        if total_weight == 0 {
            return endpoints.first().copied();
        }

        let mut counter = self.request_counter.write().await;
        *counter += 1;
        let mut accumulated_weight = 0;
        let target_weight = (*counter as u32) % total_weight;

        for endpoint in endpoints {
            accumulated_weight += endpoint.weight;
            if target_weight < accumulated_weight {
                return Some(endpoint);
            }
        }

        endpoints.first().copied()
    }

    /// 检查端点是否可用
    async fn is_endpoint_available(&self, endpoint_id: &str) -> bool {
        let health_map = self.endpoint_health.read().await;
        if let Some(health_info) = health_map.get(endpoint_id) {
            !matches!(health_info.health, EndpointHealth::Unhealthy { .. })
        } else {
            true // 新端点默认认为是健康的
        }
    }

    /// 记录请求成功
    pub async fn record_success(&self, endpoint_id: &str, response_time_ms: u64) {
        let mut health_map = self.endpoint_health.write().await;
        let health_info = health_map.entry(endpoint_id.to_string())
            .or_insert_with(EndpointHealthInfo::default);

        health_info.consecutive_failures = 0;
        health_info.consecutive_successes += 1;
        health_info.last_success = Some(Utc::now());
        health_info.last_check = Utc::now();

        // 记录响应时间
        health_info.response_times.push(response_time_ms);
        if health_info.response_times.len() > Self::RESPONSE_TIME_WINDOW {
            health_info.response_times.remove(0);
        }

        // 更新健康状态
        match &health_info.health {
            EndpointHealth::Unhealthy { .. } => {
                if health_info.consecutive_successes >= Self::RECOVERY_THRESHOLD {
                    health_info.health = EndpointHealth::Healthy;
                    println!("Endpoint {} recovered to healthy", endpoint_id);
                }
            }
            EndpointHealth::Degraded { .. } => {
                if health_info.consecutive_successes >= Self::RECOVERY_THRESHOLD {
                    health_info.health = EndpointHealth::Healthy;
                    println!("Endpoint {} recovered to healthy", endpoint_id);
                }
            }
            EndpointHealth::Healthy => {
                // 检查响应时间是否过慢
                if let Some(avg_time) = self.calculate_average_response_time(&health_info.response_times) {
                    if avg_time > 10000 { // 10秒以上认为是降级
                        health_info.health = EndpointHealth::Degraded { 
                            consecutive_failures: 0 
                        };
                        println!("Endpoint {} degraded due to slow response time", endpoint_id);
                    }
                }
            }
        }
    }

    /// 记录请求失败
    pub async fn record_failure(&self, endpoint_id: &str, error: &str) {
        let mut health_map = self.endpoint_health.write().await;
        let health_info = health_map.entry(endpoint_id.to_string())
            .or_insert_with(EndpointHealthInfo::default);

        health_info.consecutive_successes = 0;
        health_info.consecutive_failures += 1;
        health_info.last_failure = Some(Utc::now());
        health_info.last_check = Utc::now();

        println!("Endpoint {} failed: {} (consecutive failures: {})", 
                endpoint_id, error, health_info.consecutive_failures);

        // 更新健康状态
        match &health_info.health {
            EndpointHealth::Healthy => {
                if health_info.consecutive_failures >= Self::DEGRADED_THRESHOLD {
                    health_info.health = EndpointHealth::Degraded { 
                        consecutive_failures: health_info.consecutive_failures 
                    };
                    println!("Endpoint {} degraded", endpoint_id);
                }
            }
            EndpointHealth::Degraded { .. } => {
                if health_info.consecutive_failures >= Self::MAX_CONSECUTIVE_FAILURES {
                    health_info.health = EndpointHealth::Unhealthy { 
                        last_failure: Utc::now() 
                    };
                    println!("Endpoint {} marked as unhealthy", endpoint_id);
                }
            }
            EndpointHealth::Unhealthy { .. } => {
                // 保持不健康状态
            }
        }
    }

    /// 获取端点健康状态
    pub async fn get_endpoint_health(&self, endpoint_id: &str) -> EndpointHealth {
        let health_map = self.endpoint_health.read().await;
        health_map.get(endpoint_id)
            .map(|info| info.health.clone())
            .unwrap_or(EndpointHealth::Healthy)
    }

    /// 获取所有端点的健康状态
    pub async fn get_all_endpoint_health(&self) -> HashMap<String, EndpointHealth> {
        let health_map = self.endpoint_health.read().await;
        health_map.iter()
            .map(|(id, info)| (id.clone(), info.health.clone()))
            .collect()
    }

    /// 强制重置端点健康状态
    pub async fn reset_endpoint_health(&self, endpoint_id: &str) {
        let mut health_map = self.endpoint_health.write().await;
        health_map.insert(endpoint_id.to_string(), EndpointHealthInfo::default());
        println!("Reset health status for endpoint {}", endpoint_id);
    }

    /// 计算平均响应时间
    fn calculate_average_response_time(&self, response_times: &[u64]) -> Option<u64> {
        if response_times.is_empty() {
            None
        } else {
            Some(response_times.iter().sum::<u64>() / response_times.len() as u64)
        }
    }

    /// 获取端点统计信息
    pub async fn get_endpoint_stats(&self, endpoint_id: &str) -> Option<EndpointHealthInfo> {
        let health_map = self.endpoint_health.read().await;
        health_map.get(endpoint_id).cloned()
    }

    /// 定期健康检查（可在后台任务中调用）
    pub async fn periodic_health_check(&self, endpoints: &[ProxyEndpoint]) {
        let now = Utc::now();
        let mut health_map = self.endpoint_health.write().await;

        for endpoint in endpoints {
            if !endpoint.enabled {
                continue;
            }

            let health_info = health_map.entry(endpoint.id.clone())
                .or_insert_with(EndpointHealthInfo::default);

            // 如果端点长时间没有活动，执行主动健康检查
            let time_since_last_check = now.signed_duration_since(health_info.last_check);
            if time_since_last_check.num_minutes() > 5 {
                // 这里可以实现主动健康检查逻辑
                // 比如发送一个简单的HTTP请求来检查端点是否可达
                println!("Endpoint {} needs health check (last check: {} minutes ago)", 
                        endpoint.id, time_since_last_check.num_minutes());
            }
        }
    }

    /// 获取当前请求计数（用于调试）
    pub async fn get_request_count(&self) -> u64 {
        *self.request_counter.read().await
    }
}