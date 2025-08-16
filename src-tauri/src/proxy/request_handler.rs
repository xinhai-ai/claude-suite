// proxy/request_handler.rs - 请求处理和透传逻辑

use crate::proxy::types::*;
use crate::proxy::{config::ProxyConfig, stats_collector::ProxyStatsCollector, utils, client::ProxyHttpClient};
use axum::extract::Request;
use axum::response::Response;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use hyper::{HeaderMap, Method};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;
use futures_util::stream::Stream;
use std::pin::Pin;
use std::task::{Context, Poll};

/// 请求处理器
pub struct RequestHandler {
    config: Arc<tokio::sync::Mutex<ProxyConfig>>,
    stats_collector: ProxyStatsCollector,
    proxy_client: ProxyHttpClient,
    database: Arc<crate::proxy::database::ProxyDatabase>,
    /// 请求计数器（用于负载均衡）
    request_counter: Arc<AtomicU64>,
}

impl RequestHandler {
    
    /// 将二进制数据转换为十六进制字符串（限制长度以避免过大的输出）
    fn format_binary_data(&self, data: &[u8], max_hex_bytes: usize) -> String {
        if data.len() <= max_hex_bytes {
            // 如果数据不大，显示完整的十六进制
            format!("Binary data ({} bytes): {}", data.len(), hex::encode(data))
        } else {
            // 如果数据太大，只显示前面部分的十六进制
            let truncated_hex = hex::encode(&data[..max_hex_bytes]);
            format!("Binary data ({} bytes, showing first {} bytes): {}...", 
                data.len(), max_hex_bytes, truncated_hex)
        }
    }

    /// 判断是否处于debug模式
    async fn is_debug_mode(&self) -> bool {
        let config = self.config.lock().await;
        let is_debug = matches!(config.logging.level, crate::proxy::types::LogLevel::Debug);
        // 添加调试输出来确认debug模式检测
        eprintln!("🔍 Debug mode check - Level: {:?}, Is Debug: {}", config.logging.level, is_debug);
        is_debug
    }

    /// 创建新的请求处理器
    pub async fn new(config: Arc<tokio::sync::Mutex<ProxyConfig>>, stats_collector: ProxyStatsCollector) -> Result<Self, ProxyError> {
        let proxy_client = ProxyHttpClient::new()?;
        
        // 初始化数据库
        let database = Arc::new(crate::proxy::database::ProxyDatabase::new(None).await?);

        Ok(Self {
            config,
            stats_collector,
            proxy_client,
            database,
            request_counter: Arc::new(AtomicU64::new(0)),
        })
    }
    
    
    /// 创建新的请求处理器（带数据库路径）
    pub async fn new_with_db_path(
        config: Arc<tokio::sync::Mutex<ProxyConfig>>, 
        stats_collector: ProxyStatsCollector,
        db_path: &str
    ) -> Result<Self, ProxyError> {
        let proxy_client = ProxyHttpClient::new()?;
        
        // 初始化数据库
        let database = Arc::new(crate::proxy::database::ProxyDatabase::new(Some(db_path)).await?);

        Ok(Self {
            config,
            stats_collector,
            proxy_client,
            database,
            request_counter: Arc::new(AtomicU64::new(0)),
        })
    }

    /// 处理请求
    pub async fn handle_request(&self, request: Request) -> Result<Response, ProxyError> {
        let request_id = Uuid::new_v4().to_string();
        let start_time = Instant::now();
        let timestamp = Utc::now();

        // 首先提取请求信息，以便在错误处理中使用
        let method = request.method().clone();
        let uri = request.uri().clone();
        let headers = request.headers().clone();
        
        // 提取请求体
        let (_parts, body) = request.into_parts();
        let body_bytes = match tokio::time::timeout(
            std::time::Duration::from_secs(60),
            self.extract_body_bytes(body)
        ).await {
            Ok(result) => match result {
                Ok(bytes) => bytes,
                Err(e) => {
                    eprintln!("❌ Failed to extract body: {:?}", e);
                    return Err(ProxyError::NetworkError(format!("Failed to extract body: {}", e)));
                }
            },
            Err(_) => {
                eprintln!("⏱️ Body extraction timeout");
                return Err(ProxyError::NetworkError("Body extraction timeout".to_string()));
            }
        };

        // 创建新的请求对象（由于我们已经提取了所有需要的信息，不需要重新构建完整的请求）
        let empty_request = Request::builder()
            .method(method.clone())
            .uri(uri.clone())
            .body(axum::body::Body::from(body_bytes.clone()))
            .map_err(|e| ProxyError::InternalError(format!("Failed to reconstruct request: {}", e)))?;

        // 调用内部处理函数，加强错误处理
        match self.handle_request_inner(empty_request, request_id.clone(), start_time, timestamp).await {
            Ok(response) => {
                Ok(response)
            }
            Err(e) => {
                eprintln!("❌ Request failed: {} - Error: {:?}", request_id, e);
                
                // 获取请求信息以便在错误日志中包含详细信息
                let debug_mode = self.is_debug_mode().await;
                let headers_json = self.serialize_headers(&headers);
                let body_json = if debug_mode {
                    // Debug模式下记录完整请求体
                    if let Ok(body_str) = std::str::from_utf8(&body_bytes) {
                        Some(body_str.to_string())
                    } else {
                        Some(format!("Binary data ({} bytes)", body_bytes.len()))
                    }
                } else {
                    // 非Debug模式下只记录摘要
                    if let Ok(body_str) = std::str::from_utf8(&body_bytes) {
                        if let Ok(json_value) = serde_json::from_str::<serde_json::Value>(body_str) {
                            let mut summary = serde_json::Map::new();
                            if let Some(model) = json_value.get("model") {
                                summary.insert("model".to_string(), model.clone());
                            }
                            if let Some(stream) = json_value.get("stream") {
                                summary.insert("stream".to_string(), stream.clone());
                            }
                            summary.insert("content_length".to_string(), serde_json::Value::Number(body_bytes.len().into()));
                            Some(serde_json::to_string(&summary).unwrap_or_default())
                        } else {
                            Some(format!("Text content ({} bytes)", body_bytes.len()))
                        }
                    } else {
                        Some(format!("Binary data ({} bytes)", body_bytes.len()))
                    }
                };
                
                // 记录失败的请求（包含详细信息）
                let log_entry = ProxyLogEntry {
                    timestamp,
                    request_id: request_id.clone(),
                    endpoint_id: "unknown".to_string(),
                    endpoint_name: "Unknown Endpoint".to_string(),
                    client_ip: "127.0.0.1".to_string(),
                    method: method.to_string(),
                    path: uri.path().to_string(),
                    status_code: 500,
                    duration_ms: start_time.elapsed().as_millis() as u64,
                    request_size: body_bytes.len() as u64,
                    response_size: 0,
                    is_stream: false,
                    input_tokens: None,
                    output_tokens: None,
                    cache_creation_input_tokens: None,
                    cache_read_input_tokens: None,
                    model: self.extract_model_from_request(&body_bytes),
                    error_message: Some(format!("Request processing error: {:?}\nRequest details:\n- Method: {}\n- Path: {}\n- Body size: {} bytes\n- Debug mode: {}", 
                        e, method, uri.path(), body_bytes.len(), debug_mode)),
                    network_proxy_type: None,
                    attempt_count: 1,
                    load_balancing_path: Some("✗ Failed before endpoint selection".to_string()),
                    client_request_headers: headers_json,
                    client_request_body: body_json,
                    server_request_headers: None,
                    server_request_body: None,
                    server_response_headers: None,
                    server_response_body: None,
                    retry_details: None,
                    debug_mode,
                };
                
                // 异步记录错误日志（使用同步方法避免Send trait问题）
                let database_clone = self.database.clone();
                let log_entry_clone = log_entry.clone();
                tokio::task::spawn_blocking(move || {
                    if let Err(e) = database_clone.log_request_sync(&log_entry_clone) {
                        eprintln!("Failed to log error to database: {:?}", e);
                    }
                });
                
                Err(e)
            }
        }
    }

    /// 内部请求处理逻辑
    async fn handle_request_inner(
        &self,
        request: Request,
        request_id: String,
        start_time: Instant,
        timestamp: DateTime<Utc>,
    ) -> Result<Response, ProxyError> {

        // 提取请求信息
        let method = request.method().clone();
        let uri = request.uri().clone();
        let headers = request.headers().clone();
        let (_parts, body) = request.into_parts();
        let body_bytes = match tokio::time::timeout(
            std::time::Duration::from_secs(60), // 60秒超时（非流式传输的两倍时间）
            self.extract_body_bytes(body)
        ).await {
            Ok(result) => match result {
                Ok(bytes) => {
                    bytes
                }
                Err(e) => {
                    eprintln!("❌ Failed to extract body: {:?}", e);
                    return Err(ProxyError::NetworkError(format!("Failed to extract body: {}", e)));
                }
            },
            Err(_) => {
                eprintln!("⏱️ Body extraction timeout");
                return Err(ProxyError::NetworkError("Body extraction timeout".to_string()));
            }
        };
        let optimized_body_bytes = body_bytes.clone();
        // 优化请求body结构 - 将system键置于messages键前方
        //let optimized_body_bytes = match utils::optimize_request_body(&body_bytes) {
           // Ok(optimized) => optimized,
            //Err(e) => {
                //eprintln!("⚠️ Failed to optimize request body, using original: {}", e);
                //body_bytes.to_vec()
            //}
        //};
        
        // 检测是否为流式请求
        let is_stream = utils::detect_streaming_request(&optimized_body_bytes)
            .unwrap_or(false);
        
        // 创建预日志条目（请求接收时立即记录）
        let debug_mode = self.is_debug_mode().await;
        let model = self.extract_model_from_request(&optimized_body_bytes);
        let client_ip = "127.0.0.1".to_string(); // TODO: 从请求中提取真实IP
        
        let headers_json = self.serialize_headers(&headers);
        let body_json = if debug_mode {
            // Debug模式下记录完整请求体
            if let Ok(body_str) = std::str::from_utf8(&optimized_body_bytes) {
                Some(body_str.to_string())
            } else {
                Some(format!("Binary data ({} bytes)", optimized_body_bytes.len()))
            }
        } else {
            // 非Debug模式下只记录摘要
            if let Ok(body_str) = std::str::from_utf8(&optimized_body_bytes) {
                if let Ok(json_value) = serde_json::from_str::<serde_json::Value>(body_str) {
                    let mut summary = serde_json::Map::new();
                    if let Some(model) = json_value.get("model") {
                        summary.insert("model".to_string(), model.clone());
                    }
                    if let Some(stream) = json_value.get("stream") {
                        summary.insert("stream".to_string(), stream.clone());
                    }
                    summary.insert("content_length".to_string(), serde_json::Value::Number(optimized_body_bytes.len().into()));
                    Some(serde_json::to_string(&summary).unwrap_or_default())
                } else {
                    Some(format!("Text content ({} bytes)", optimized_body_bytes.len()))
                }
            } else {
                Some(format!("Binary data ({} bytes)", optimized_body_bytes.len()))
            }
        };
        
        let pre_log_entry = PreLogEntry {
            request_id: request_id.clone(),
            timestamp,
            client_ip: client_ip.clone(),
            method: method.to_string(),
            path: uri.path().to_string(),
            is_stream,
            client_request_headers: headers_json,
            client_request_body: body_json,
            model: model.clone(),
            status: RequestStatus::Received,
            status_updates: Vec::new(),
            debug_mode,
        };
        
        // 立即创建预日志记录
        if let Err(e) = self.database.create_pre_log(&pre_log_entry) {
            eprintln!("⚠️ Failed to create pre-log entry: {:?}", e);
        }
        
        // 获取按优先级排序的启用端点列表
        let (enabled_endpoints, max_attempts_per_endpoint) = {
            let config = self.config.lock().await;
            let endpoints: Vec<ProxyEndpoint> = config.get_enabled_endpoints()
                .into_iter()
                .map(|e| e.clone())
                .collect();
            (endpoints, config.load_balancing.retry_attempts)
        };
        
        if enabled_endpoints.is_empty() {
            eprintln!("❌ No available endpoints found");
            // 记录详细的错误日志，包含请求信息
            let debug_mode = self.is_debug_mode().await;
            let headers_json = self.serialize_headers(&headers);
            let body_json = if debug_mode {
                if let Ok(body_str) = std::str::from_utf8(&optimized_body_bytes) {
                    Some(body_str.to_string())
                } else {
                    Some(format!("Binary data ({} bytes)", optimized_body_bytes.len()))
                }
            } else {
                if let Ok(body_str) = std::str::from_utf8(&optimized_body_bytes) {
                    if let Ok(json_value) = serde_json::from_str::<serde_json::Value>(body_str) {
                        let mut summary = serde_json::Map::new();
                        if let Some(model) = json_value.get("model") {
                            summary.insert("model".to_string(), model.clone());
                        }
                        if let Some(stream) = json_value.get("stream") {
                            summary.insert("stream".to_string(), stream.clone());
                        }
                        summary.insert("content_length".to_string(), serde_json::Value::Number(optimized_body_bytes.len().into()));
                        Some(serde_json::to_string(&summary).unwrap_or_default())
                    } else {
                        Some(format!("Text content ({} bytes)", optimized_body_bytes.len()))
                    }
                } else {
                    Some(format!("Binary data ({} bytes)", optimized_body_bytes.len()))
                }
            };
            
            let log_entry = ProxyLogEntry {
                timestamp,
                request_id: request_id.clone(),
                endpoint_id: "none".to_string(),
                endpoint_name: "No Available Endpoints".to_string(),
                client_ip: "127.0.0.1".to_string(),
                method: method.to_string(),
                path: uri.path().to_string(),
                status_code: 503,
                duration_ms: start_time.elapsed().as_millis() as u64,
                request_size: optimized_body_bytes.len() as u64,
                response_size: 0,
                is_stream,
                input_tokens: None,
                output_tokens: None,
                cache_creation_input_tokens: None,
                cache_read_input_tokens: None,
                model: self.extract_model_from_request(&optimized_body_bytes),
                error_message: Some("No available endpoints configured".to_string()),
                network_proxy_type: None,
                attempt_count: 0,
                load_balancing_path: Some("✗ No endpoints available".to_string()),
                client_request_headers: headers_json,
                client_request_body: body_json,
                server_request_headers: None,
                server_request_body: None,
                server_response_headers: None,
                server_response_body: None,
                retry_details: None,
                debug_mode,
            };
            
            // 异步记录错误日志
            let database_clone = self.database.clone();
            let log_entry_clone = log_entry.clone();
            tokio::task::spawn_blocking(move || {
                if let Err(e) = database_clone.log_request_sync(&log_entry_clone) {
                    eprintln!("Failed to log no-endpoints error to database: {:?}", e);
                }
            });
            
            return Err(ProxyError::Endpoint("No available endpoints".to_string()));
        }
        
        let mut last_error = None;
        let mut total_attempts = 0;
        let mut retry_details = Vec::<RetryDetail>::new();
        
        // 遍历每个端点，对每个端点进行完整的重试
        for endpoint in &enabled_endpoints {
            eprintln!("🎯 Trying endpoint: {} (priority: {})", endpoint.name, endpoint.priority);
            
            // 对当前端点进行重试
            for attempt in 1..=max_attempts_per_endpoint {
                total_attempts += 1;
                let attempt_start = Instant::now();
                
                // 更新预日志：连接中（只在第一次尝试时更新，避免频繁状态变化）
                if attempt == 1 {
                    if let Err(e) = self.database.update_pre_log_status(
                        &request_id, 
                        &RequestStatus::Connecting { 
                            endpoint_name: endpoint.name.clone(), 
                            attempt 
                        }, 
                        Some(&format!("Connecting to endpoint: {}", endpoint.name))
                    ) {
                        eprintln!("⚠️ Failed to update pre-log status (connecting): {:?}", e);
                    }
                }
                
                match if is_stream {
                    // 流式请求处理
                    self.handle_streaming_request(
                        endpoint,
                        &method,
                        &uri.to_string(),
                        &headers,
                        &optimized_body_bytes,
                        &start_time,
                        &request_id,
                        &timestamp,
                        total_attempts,
                        &retry_details,
                    ).await
                } else {
                    // 非流式请求处理 - 但转换为对服务器的流式请求
                    self.handle_non_streaming_with_server_streaming(
                        endpoint,
                        &method,
                        &uri.to_string(),
                        &headers,
                        &optimized_body_bytes,
                        &start_time,
                        &request_id,
                        &timestamp,
                        total_attempts,
                    ).await
                } {
                    Ok(response) => {
                        // 检查HTTP状态码是否需要重试
                        let status_code = response.status().as_u16();
                        if should_retry_status_code(status_code) {
                            // 完全消费失败的响应体，避免数据累积和重复内容
                            // 注意：这里的response是axum::Response，需要转换为body然后读取
                            let (_parts, body) = response.into_parts();
                            let response_body_result = tokio::time::timeout(
                                std::time::Duration::from_secs(5), // 5秒超时读取错误响应
                                axum::body::to_bytes(body, 1024 * 1024) // 限制1MB错误响应大小
                            ).await;
                            
                            let error_body = match response_body_result {
                                Ok(Ok(bytes)) => {
                                    let body_str = String::from_utf8_lossy(&bytes);
                                    if body_str.len() > 200 {
                                        Some(format!("{}...", &body_str[..200]))
                                    } else {
                                        Some(body_str.to_string())
                                    }
                                }
                                Ok(Err(e)) => {
                                    eprintln!("⚠️ Failed to read error response body: {}", e);
                                    Some(format!("Failed to read body: {}", e))
                                }
                                Err(_) => {
                                    eprintln!("⚠️ Timeout reading error response body");
                                    Some("Response body read timeout".to_string())
                                }
                            };
                            
                            // 记录本次尝试失败（包含响应内容用于调试）
                            retry_details.push(RetryDetail {
                                attempt: total_attempts,
                                endpoint_id: endpoint.id.clone(),
                                endpoint_name: endpoint.name.clone(),
                                duration_ms: attempt_start.elapsed().as_millis() as u64,
                                status_code: Some(status_code),
                                error_message: Some(format!("HTTP {} error{}", 
                                    status_code,
                                    if let Some(body) = error_body {
                                        format!(": {}", body)
                                    } else {
                                        String::new()
                                    }
                                )),
                                timestamp: Utc::now(),
                            });
                            
                            eprintln!("⚠️ HTTP {} error on endpoint {} (attempt {}), response consumed, will retry", 
                                status_code, endpoint.name, attempt);
                            
                            // 如果不是当前端点的最后一次重试，等待后继续重试
                            if attempt < max_attempts_per_endpoint {
                                tokio::time::sleep(std::time::Duration::from_millis(100 * attempt as u64)).await;
                                continue; // 继续重试当前端点
                            }
                            // 如果是最后一次重试，继续下一个端点
                            last_error = Some(ProxyError::HttpError(status_code, format!("HTTP {} error", status_code)));
                        } else {
                            // 请求成功，但不立即更新为完成状态
                            // 对于流式请求，状态将在流处理中管理
                            // 对于非流式请求，状态将在日志记录时处理
                            eprintln!("✅ Request succeeded on endpoint: {} (attempt {})", endpoint.name, attempt);
                            return Ok(response);
                        }
                    }
                    Err(error) => {
                        // 记录本次尝试失败
                        retry_details.push(RetryDetail {
                            attempt: total_attempts,
                            endpoint_id: endpoint.id.clone(),
                            endpoint_name: endpoint.name.clone(),
                            duration_ms: attempt_start.elapsed().as_millis() as u64,
                            status_code: None,
                            error_message: Some(error.to_string()),
                            timestamp: Utc::now(),
                        });
                        last_error = Some(error);
                        
                        eprintln!("❌ Attempt {} failed for endpoint {}: {:?}", attempt, endpoint.name, last_error.as_ref().unwrap());
                        
                        // 如果不是当前端点的最后一次重试，等待后继续重试
                        if attempt < max_attempts_per_endpoint {
                            tokio::time::sleep(std::time::Duration::from_millis(100 * attempt as u64)).await;
                        }
                    }
                }
            }
            
            eprintln!("💔 All {} attempts failed for endpoint: {}", max_attempts_per_endpoint, endpoint.name);
        }

        // 所有端点都失败了，记录最终的错误日志
        let duration = start_time.elapsed();
        let error_message = last_error.as_ref()
            .map(|e| e.to_string())
            .unwrap_or_else(|| "Unknown error".to_string());
            
        // 更新预日志状态为失败
        if let Err(e) = self.database.update_pre_log_status(
            &request_id,
            &RequestStatus::Failed { error: error_message.clone() },
            Some(&format!("All {} endpoints failed after {} attempts", enabled_endpoints.len(), total_attempts))
        ) {
            eprintln!("⚠️ Failed to update pre-log status (failed): {:?}", e);
        }
        let retry_details_json = if retry_details.is_empty() {
            None
        } else {
            serde_json::to_string(&retry_details).ok()
        };
        
        // 使用最后一个尝试的端点作为记录的端点（或第一个端点如果没有任何尝试）
        let final_endpoint = retry_details.last()
            .and_then(|detail| {
                enabled_endpoints.iter().find(|e| e.id == detail.endpoint_id)
            })
            .or_else(|| enabled_endpoints.first())
            .expect("Should have at least one endpoint");
            
        // 获取网络代理配置
        let network_proxy_type = self.get_effective_network_proxy(final_endpoint).await.map(|p| {
            match &p.proxy_type {
                NetworkProxyType::Http => "HTTP".to_string(),
                NetworkProxyType::Https => "HTTPS".to_string(),
                NetworkProxyType::Socks5 => "SOCKS5".to_string(),
            }
        });
        
        let debug_mode = self.is_debug_mode().await;
            
        let log_entry = ProxyLogEntry {
            timestamp,
            request_id: request_id.clone(),
            endpoint_id: final_endpoint.id.clone(),
            endpoint_name: final_endpoint.name.clone(),
            client_ip: "127.0.0.1".to_string(),
            method: method.to_string(),
            path: uri.path().to_string(),
            status_code: 502,
            duration_ms: duration.as_millis() as u64,
            request_size: optimized_body_bytes.len() as u64,
            response_size: 0,
            is_stream,
            input_tokens: None,
            output_tokens: None,
            cache_creation_input_tokens: None,
            cache_read_input_tokens: None,
            model: self.extract_model_from_request(&optimized_body_bytes),
            error_message: Some(error_message.clone()),
            network_proxy_type,
            attempt_count: total_attempts,
            load_balancing_path: Some(format!(
                "✗ Failed to reach any endpoint after {} total attempts across {} endpoints", 
                total_attempts, enabled_endpoints.len()
            )),
            client_request_headers: None,
            client_request_body: None,
            server_request_headers: None,
            server_request_body: None,
            server_response_headers: None,
            server_response_body: None,
            retry_details: retry_details_json,
            debug_mode,
        };

        self.stats_collector.record_request(log_entry.clone()).await;
        
        // 同时写入数据库进行持久化存储（使用spawn_blocking避免Send trait问题）
        let database_clone = self.database.clone();
        let log_entry_clone = log_entry.clone();
        let request_id_clone = request_id.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(e) = database_clone.log_request_sync(&log_entry_clone) {
                eprintln!("Failed to persist failed request log to database: {}", e);
            } else {
                // 最终日志记录成功后清理预日志
                if let Err(e) = database_clone.cleanup_pre_log(&request_id_clone) {
                    eprintln!("Failed to cleanup pre-log: {}", e);
                }
            }
        });
        Err(last_error.unwrap_or_else(|| ProxyError::NetworkError("Request failed".to_string())))
    }

    /// 序列化headers到JSON字符串
    fn serialize_headers(&self, headers: &HeaderMap) -> Option<String> {
        let mut headers_map = serde_json::Map::new();
        for (name, value) in headers.iter() {
            if let Ok(value_str) = value.to_str() {
                // 敏感信息脱敏
                let display_value = if name.as_str().to_lowercase().contains("authorization") 
                    || name.as_str().to_lowercase().contains("token") 
                    || name.as_str().to_lowercase().contains("key") 
                    || name.as_str().to_lowercase().contains("cookie") {
                    format!("{}***", &value_str[..8.min(value_str.len())])
                } else {
                    value_str.to_string()
                };
                headers_map.insert(name.to_string(), serde_json::Value::String(display_value));
            }
        }
        serde_json::to_string(&headers_map).ok()
    }

    /// 获取实际使用的网络代理配置（优先使用端点级别，然后是全局）
    async fn get_effective_network_proxy<'a>(&'a self, endpoint: &'a ProxyEndpoint) -> Option<NetworkProxyConfig> {
        if let Some(proxy) = &endpoint.network_proxy {
            Some(proxy.clone())
        } else {
            let config = self.config.lock().await;
            config.global_network_proxy.clone()
        }
    }
    
    /// 转发请求到指定端点
    async fn forward_request(
        &self,
        endpoint: &ProxyEndpoint,
        method: &Method,
        original_uri: &str,
        headers: &HeaderMap,
        body: &[u8],
        _is_stream: bool,
    ) -> Result<reqwest::Response, ProxyError> {
        // 添加调试信息：检查请求体中的model字段
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(body) {
            if let Some(model) = json.get("model") {
                eprintln!("🔍 [DEBUG] Forwarding request with model: {:?}", model);
            } else {
                eprintln!("🔍 [DEBUG] Forwarding request with NO model field");
            }
        } else {
            eprintln!("🔍 [DEBUG] Forwarding request with non-JSON body");
        }
        // 构建headers map
        let mut header_map = reqwest::header::HeaderMap::new();
        for (name, value) in headers.iter() {
            if name == "host" || name == "content-length" || name == "transfer-encoding" {
                continue;
            }
            
            if let Ok(value_str) = value.to_str() {
                if let Ok(header_value) = reqwest::header::HeaderValue::from_str(value_str) {
                    header_map.insert(name, header_value);
                }
            }
        }

        // 确保支持所有常见的内容编码
        if !header_map.contains_key("accept-encoding") {
            if let Ok(encoding_value) = reqwest::header::HeaderValue::from_str("gzip, deflate, br, identity") {
                header_map.insert("accept-encoding", encoding_value);
            }
        }

        // 确保设置Content-Type为application/json（当有请求体时）
        if !body.is_empty() && !header_map.contains_key("content-type") {
            let content_type_value = reqwest::header::HeaderValue::from_static("application/json");
            header_map.insert("content-type", content_type_value);
            eprintln!("📄 [DEBUG] Added Content-Type: application/json header");
        }

        if let Ok(parsed_url) = url::Url::parse(&endpoint.url) {
            if let Some(host_str) = parsed_url.host_str() {
                let host_value = if let Some(port) = parsed_url.port() {
                    // 如果URL包含非标准端口，包含端口号
                    format!("{}:{}", host_str, port)
                } else {
                    host_str.to_string()
                };
                
                if let Ok(header_value) = reqwest::header::HeaderValue::from_str(&host_value) {
                    header_map.insert(reqwest::header::HOST, header_value);
                }
                if let Some(accept_encoding) = header_map.get("accept-encoding") {
                    if let Ok(encoding_str) = accept_encoding.to_str() {


                    }
                }
            }
        }

        // 应用端点的认证配置，覆写相关headers
        if let Some(auth_config) = &endpoint.auth_config {
            match auth_config.auth_type {
                crate::proxy::types::AuthType::ApiKey => {
                    let header_name = auth_config.header_name.as_deref().unwrap_or("x-api-key");
                    if let Ok(header_name) = reqwest::header::HeaderName::from_bytes(header_name.as_bytes()) {
                        // 确保token有sk-前缀（自定义中转站token除外）
                        let token_with_prefix = if auth_config.is_custom_relay_token {
                            // 自定义中转站的token不添加前缀
                            auth_config.token.clone()
                        } else if auth_config.token.starts_with("sk-") {
                            auth_config.token.clone()
                        } else {
                            format!("sk-{}", auth_config.token)
                        };
                        if let Ok(header_value) = reqwest::header::HeaderValue::from_str(&token_with_prefix) {
                            header_map.insert(header_name, header_value);
                        }
                    }
                },
                crate::proxy::types::AuthType::BearerToken => {
                    // 确保token有sk-前缀（自定义中转站token除外）
                    let token_with_prefix = if auth_config.is_custom_relay_token {
                        // 自定义中转站的token不添加前缀
                        auth_config.token.clone()
                    } else if auth_config.token.starts_with("sk-") {
                        auth_config.token.clone()
                    } else {
                        format!("sk-{}", auth_config.token)
                    };
                    let auth_value = format!("Bearer {}", token_with_prefix);
                    if let Ok(header_value) = reqwest::header::HeaderValue::from_str(&auth_value) {
                        header_map.insert(reqwest::header::AUTHORIZATION, header_value);
                    }
                },
                crate::proxy::types::AuthType::CustomHeader => {
                    if let Some(header_name) = &auth_config.header_name {
                        if let Ok(header_name) = reqwest::header::HeaderName::from_bytes(header_name.as_bytes()) {
                            // 确保token有sk-前缀（自定义中转站token除外）
                            let token_with_prefix = if auth_config.is_custom_relay_token {
                                // 自定义中转站的token不添加前缀
                                auth_config.token.clone()
                            } else if auth_config.token.starts_with("sk-") {
                                auth_config.token.clone()
                            } else {
                                format!("sk-{}", auth_config.token)
                            };
                            if let Ok(header_value) = reqwest::header::HeaderValue::from_str(&token_with_prefix) {
                                header_map.insert(header_name, header_value);
                            }
                        }
                    }
                }
            }
        } else if !endpoint.api_key.is_empty() {
            let token_with_prefix = if endpoint.api_key.starts_with("sk-") {
                endpoint.api_key.clone()
            } else {
                format!("sk-{}", endpoint.api_key)
            };
            if let Ok(header_value) = reqwest::header::HeaderValue::from_str(&token_with_prefix) {
                header_map.insert("x-api-key", header_value);
            }
        } 

        // 构建完整的目标URL，包含原始请求的路径
        let target_url = if original_uri.starts_with('/') {
            // 如果原始URI是相对路径，拼接到端点URL
            let mut base_url = endpoint.url.clone();
            if base_url.ends_with('/') && original_uri.starts_with('/') {
                base_url.pop(); // 移除末尾的斜杠避免双斜杠
            }
            format!("{}{}", base_url, original_uri)
        } else {
            // 如果原始URI是完整URL，使用端点URL替换协议和域名部分
            if let Ok(original_url) = url::Url::parse(original_uri) {
                if let Ok(base_url) = url::Url::parse(&endpoint.url) {
                    let mut target = base_url.clone();
                    target.set_path(original_url.path());
                    target.set_query(original_url.query());
                    target.to_string()
                } else {
                    endpoint.url.clone()
                }
            } else {
                // 如果解析失败，使用端点URL
                endpoint.url.clone()
            }
        };
        
        // 根据endpoint配置代理客户端（优先使用端点级别的网络代理，然后是全局代理）
        let effective_proxy_config = self.get_effective_network_proxy(endpoint).await;
        // 打印body
        eprintln!("🔍 [DEBUG] Forwarding request body: {:?}", String::from_utf8_lossy(&body));
        let response = self.proxy_client.send_request(
            reqwest::Method::from_bytes(method.as_str().as_bytes())
                .map_err(|e| ProxyError::NetworkError(format!("Invalid HTTP method: {}", e)))?,
            &target_url,
            Some(header_map),
            if body.is_empty() { None } else { Some(body.to_vec()) },
            effective_proxy_config.as_ref(),
            Some(endpoint.timeout_ms),
        ).await?;

        Ok(response)
    }

    /// 提取请求体字节
    async fn extract_body_bytes(&self, body: axum::body::Body) -> Result<Bytes, ProxyError> {
        use axum::body::to_bytes;
        
        // 限制最大body大小为100MB
        const MAX_BODY_SIZE: usize = 100 * 1024 * 1024;
        
        let body_bytes = to_bytes(body, MAX_BODY_SIZE)
            .await
            .map_err(|e| {
                eprintln!("Failed to read body: {:?}", e);
                ProxyError::NetworkError(format!("Failed to read body: {}", e))
            })?;
            

            
        Ok(body_bytes)
    }

    /// 从请求中提取模型名称
    fn extract_model_from_request(&self, body: &[u8]) -> Option<String> {
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(body) {
            json.get("model")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        } else {
            None
        }
    }

    /// 选择可用的端点
    async fn select_endpoint(&self) -> Option<ProxyEndpoint> {
        // 获取当前请求计数
        let request_count = self.request_counter.fetch_add(1, Ordering::Relaxed);
        
        // 使用配置的负载均衡策略选择端点
        let config = self.config.lock().await;
        config.select_endpoint(request_count).map(|e| e.clone())
    }

    /// 获取当前请求计数
    pub fn get_request_count(&self) -> u64 {
        self.request_counter.load(Ordering::Relaxed)
    }

    /// 重置请求计数器
    pub fn reset_request_count(&self) {
        self.request_counter.store(0, Ordering::Relaxed);
    }
    
    /// 创建详细的日志记录
    async fn create_detailed_log_entry(
        &self,
        timestamp: &DateTime<Utc>,
        request_id: &str,
        endpoint: &ProxyEndpoint,
        method: &hyper::Method,
        uri: &hyper::Uri,
        headers: &HeaderMap,
        body_bytes: &[u8],
        response_headers: &HeaderMap,
        response_bytes: &[u8],
        duration: &std::time::Duration,
        is_stream: bool,
        input_tokens: u32,
        output_tokens: u32,
        cache_creation_tokens: u32,
        cache_read_tokens: u32,
        status_code: u16,
        attempt_count: u32,
        retry_details: &[RetryDetail],
    ) -> ProxyLogEntry {
        let is_debug_mode = self.is_debug_mode().await;
        
        // 序列化headers到JSON
        let headers_to_json = |headers: &HeaderMap| -> Option<String> {
            let mut headers_map = serde_json::Map::new();
            for (name, value) in headers.iter() {
                if let Ok(value_str) = value.to_str() {
                    // 敏感信息脱敏
                    let display_value = if name.as_str().to_lowercase().contains("authorization") 
                        || name.as_str().to_lowercase().contains("token") 
                        || name.as_str().to_lowercase().contains("key") 
                        || name.as_str().to_lowercase().contains("cookie") {
                        format!("{}***", &value_str[..8.min(value_str.len())])
                    } else {
                        value_str.to_string()
                    };
                    headers_map.insert(name.to_string(), serde_json::Value::String(display_value));
                }
            }
            serde_json::to_string(&headers_map).ok()
        };
        
        // 处理请求体内容（debug模式下完整记录，非debug模式下部分记录）
        let client_request_body = if is_debug_mode {
            // Debug模式：完整记录请求体
            if let Ok(body_str) = std::str::from_utf8(body_bytes) {
                Some(body_str.to_string())
            } else {
                // 二进制数据显示十六进制格式（debug模式下显示更多）
                Some(self.format_binary_data(body_bytes, 1024))
            }
        } else {
            // 非Debug模式：仅记录部分信息
            if let Ok(body_str) = std::str::from_utf8(body_bytes) {
                if let Ok(json_value) = serde_json::from_str::<serde_json::Value>(body_str) {
                    // 提取关键信息但不包含完整内容
                    let mut summary = serde_json::Map::new();
                    if let Some(model) = json_value.get("model") {
                        summary.insert("model".to_string(), model.clone());
                    }
                    if let Some(stream) = json_value.get("stream") {
                        summary.insert("stream".to_string(), stream.clone());
                    }
                    summary.insert("content_length".to_string(), serde_json::Value::Number(body_bytes.len().into()));
                    Some(serde_json::to_string(&summary).unwrap_or_default())
                } else {
                    Some(format!("Text content ({} bytes)", body_bytes.len()))
                }
            } else {
                // 二进制数据显示十六进制格式（非debug模式下显示较少）
                Some(self.format_binary_data(body_bytes, 256))
            }
        };
        
        // 服务器响应体（总是完整记录）
        let server_response_body = if let Ok(response_str) = std::str::from_utf8(response_bytes) {
            Some(response_str.to_string())
        } else {
            // 二进制响应数据显示十六进制格式
            Some(self.format_binary_data(response_bytes, if is_debug_mode { 1024 } else { 256 }))
        };
        
        // 序列化重试详情
        let retry_details_json = if retry_details.is_empty() {
            None
        } else {
            serde_json::to_string(retry_details).ok()
        };
        
        // 构建负载均衡路径记录
        let load_balancing_path = Some(format!(
            "✓ Routed to endpoint: {} (priority: {}, weight: {}) - attempt {} of {}",
            endpoint.name, endpoint.priority, endpoint.weight, attempt_count, attempt_count
        ));
        
        ProxyLogEntry {
            timestamp: *timestamp,
            request_id: request_id.to_string(),
            endpoint_id: endpoint.id.clone(),
            endpoint_name: endpoint.name.clone(),
            client_ip: "127.0.0.1".to_string(),
            method: method.to_string(),
            path: uri.path().to_string(),
            status_code,
            duration_ms: duration.as_millis() as u64,
            request_size: body_bytes.len() as u64,
            response_size: response_bytes.len() as u64,
            is_stream,
            input_tokens: if input_tokens > 0 { Some(input_tokens as u64) } else { None },
            output_tokens: if output_tokens > 0 { Some(output_tokens as u64) } else { None },
            cache_creation_input_tokens: if cache_creation_tokens > 0 { Some(cache_creation_tokens as u64) } else { None },
            cache_read_input_tokens: if cache_read_tokens > 0 { Some(cache_read_tokens as u64) } else { None },
            model: self.extract_model_from_request(body_bytes),
            error_message: None,
            network_proxy_type: self.get_effective_network_proxy(endpoint).await.map(|p| {
                match &p.proxy_type {
                    NetworkProxyType::Http => "HTTP".to_string(),
                    NetworkProxyType::Https => "HTTPS".to_string(),
                    NetworkProxyType::Socks5 => "SOCKS5".to_string(),
                }
            }),
            attempt_count,
            load_balancing_path,
            client_request_headers: headers_to_json(headers),
            client_request_body: client_request_body.clone(),
            server_request_headers: headers_to_json(headers), // 转发的headers可能与客户端略有不同
            server_request_body: client_request_body, // 通常与客户端请求体相同
            server_response_headers: headers_to_json(response_headers),
            server_response_body,
            retry_details: retry_details_json,
            debug_mode: is_debug_mode,
        }
    }

    /// 格式化字节大小
    fn format_bytes(&self, bytes: u64) -> String {
        if bytes < 1024 {
            format!("{}B", bytes)
        } else if bytes < 1024 * 1024 {
            format!("{:.1}KB", bytes as f64 / 1024.0)
        } else {
            format!("{:.1}MB", bytes as f64 / (1024.0 * 1024.0))
        }
    }

    /// 处理流式请求
    async fn handle_streaming_request(
        &self,
        endpoint: &ProxyEndpoint,
        method: &Method,
        uri: &str,
        headers: &HeaderMap,
        body_bytes: &[u8],
        start_time: &Instant,
        request_id: &str,
        timestamp: &DateTime<Utc>,
        attempt: u32,
        retry_details: &[RetryDetail],
    ) -> Result<Response<axum::body::Body>, ProxyError> {
        // 转发请求获取流式响应
        let response = self.forward_request(
            endpoint,
            method,
            uri,
            headers,
            body_bytes,
            true,
        ).await?;

        let status_code = response.status().as_u16();
        let response_headers = response.headers().clone();

        // 检查content-type是否表明返回了binary数据
        if let Some(content_type) = response_headers.get("content-type") {
            if let Ok(content_type_str) = content_type.to_str() {
                // 如果content-type是text/plain; charset=utf-8，说明服务器返回了binary数据
                if content_type_str.contains("text/plain") && content_type_str.contains("charset=utf-8") {
                    eprintln!("🔄 Detected binary response (content-type: {}), will retry", content_type_str);
                    return Err(ProxyError::BinaryDataDetected);
                }
            }
        }

        // 获取全局网络代理配置
        let global_network_proxy = {
            let config = self.config.lock().await;
            config.global_network_proxy.clone()
        };
        
        // 更新预日志：开始流式传输
        if let Err(e) = self.database.update_pre_log_status(
            request_id,
            &RequestStatus::Streaming { 
                endpoint_name: endpoint.name.clone(), 
                bytes_sent: 0, 
                estimated_total: None 
            },
            Some(&format!("Starting streaming response from {}", endpoint.name))
        ) {
            eprintln!("⚠️ Failed to update pre-log status (streaming start): {:?}", e);
        }

        // 创建流式响应包装器
        let streaming_body = StreamingResponseBody::new(
            response,
            self.database.clone(),
            self.stats_collector.clone(),
            endpoint.clone(),
            method.to_string(),
            uri.to_string(),
            body_bytes.to_vec(),
            start_time.clone(),
            request_id.to_string(),
            timestamp.clone(),
            attempt,
            status_code,
            headers.clone(), // 请求头
            response_headers.clone(), // 响应头
            retry_details.to_vec(), // 传入完整的重试详情
            self.is_debug_mode().await, // 传入debug模式状态
            global_network_proxy, // 传入全局网络代理配置
        );

        // 构建流式响应
        let mut response_builder = Response::builder().status(status_code);

        // 复制响应头
        for (name, value) in response_headers.iter() {
            response_builder = response_builder.header(name, value);
        }

        // 确保设置正确的流式响应头
        response_builder = response_builder
            .header("Content-Type", "text/event-stream")
            .header("Cache-Control", "no-cache")
            .header("Connection", "keep-alive");

        let body = axum::body::Body::from_stream(streaming_body);
        response_builder
            .body(body)
            .map_err(|e| ProxyError::InternalError(format!("Failed to build streaming response: {}", e)))
    }

    /// 处理非流式客户端请求但使用流式服务器请求（新增功能）
    async fn handle_non_streaming_with_server_streaming(
        &self,
        endpoint: &ProxyEndpoint,
        method: &Method,
        uri: &str,
        headers: &HeaderMap,
        body_bytes: &[u8],
        start_time: &Instant,
        request_id: &str,
        timestamp: &DateTime<Utc>,
        attempt: u32,
    ) -> Result<Response<axum::body::Body>, ProxyError> {
        eprintln!("🔄 Converting non-streaming client request to streaming server request (Request ID: {})", request_id);

        // 1. 修改请求体，强制开启流式模式
        let mut modified_body = body_bytes.to_vec();
        if let Ok(mut json_value) = serde_json::from_slice::<serde_json::Value>(body_bytes) {
            // 强制设置 stream: true
            json_value["stream"] = serde_json::Value::Bool(true);
            if let Ok(modified_json) = serde_json::to_vec(&json_value) {
                modified_body = modified_json;
            }
        }

        // 2. 转发流式请求到服务器
        let response = self.forward_request(
            endpoint,
            method,
            uri,
            headers,
            &modified_body,
            true, // 告知这是流式请求
        ).await?;

        let status_code = response.status().as_u16();
        let response_headers = response.headers().clone();

        let global_network_proxy = {
            let config = self.config.lock().await;
            config.global_network_proxy.clone()
        };

        // 3. 创建流式响应解析器，将SSE格式转换为完整的JSON响应
        let streaming_to_json_body = StreamingToJsonResponseBody::new(
            response,
            self.database.clone(),
            self.stats_collector.clone(),
            endpoint.clone(),
            method.to_string(),
            uri.to_string(),
            body_bytes.to_vec(), // 使用原始请求体用于日志记录
            start_time.clone(),
            request_id.to_string(),
            timestamp.clone(),
            attempt,
            status_code,
            headers.clone(),
            response_headers.clone(),
            self.is_debug_mode().await,
            global_network_proxy,
        );

        // 4. 构建非流式响应（内容将从SSE转换而来）
        let mut response_builder = Response::builder().status(status_code);

        // 复制必要的响应头，但去掉流式相关的头
        for (name, value) in response_headers.iter() {
            let header_name = name.as_str().to_lowercase();
            // 跳过流式响应特有的头部
            if header_name == "content-type" && 
               value.to_str().unwrap_or("").contains("text/event-stream") {
                // 改为JSON响应
                response_builder = response_builder.header("Content-Type", "application/json");
            } else if header_name != "cache-control" && 
                      header_name != "connection" &&
                      header_name != "transfer-encoding" {
                response_builder = response_builder.header(name, value);
            }
        }

        let body = axum::body::Body::from_stream(streaming_to_json_body);
        response_builder
            .body(body)
            .map_err(|e| ProxyError::InternalError(format!("Failed to build converted response: {}", e)))
    }

    /// 处理常规请求（保留原有方法用于备用）
    async fn handle_regular_request(
        &self,
        endpoint: &ProxyEndpoint,
        method: &Method,
        uri: &str,
        headers: &HeaderMap,
        body_bytes: &[u8],
        start_time: &Instant,
        request_id: &str,
        timestamp: &DateTime<Utc>,
        attempt: u32,
    ) -> Result<Response<axum::body::Body>, ProxyError> {
        // 转发请求
        let response = self.forward_request(
            endpoint,
            method,
            uri,
            headers,
            body_bytes,
            false,
        ).await?;

        let status_code = response.status().as_u16();
        let response_headers = response.headers().clone();
        
        // 提取响应体
        let response_bytes = match tokio::time::timeout(
            std::time::Duration::from_secs(120), // 120秒超时（非流式传输的两倍时间）
            response.bytes()
        ).await {
            Ok(Ok(bytes)) => bytes,
            Ok(Err(e)) => {
                return Err(ProxyError::NetworkError(format!("Failed to read response: {}", e)));
            }
            Err(_) => {
                return Err(ProxyError::NetworkError("Response reading timeout".to_string()));
            }
        };

        let duration = start_time.elapsed();
        
        // 提取token使用情况，包括缓存tokens
        let (input_tokens, output_tokens, cache_creation_tokens, cache_read_tokens) = 
            utils::extract_token_usage(&response_bytes)
                .map(|(input, output)| (input, output, 0u32, 0u32)) // 常规响应中没有缓存信息
                .unwrap_or((0, 0, 0, 0));

        // 为成功的请求创建第一次尝试的重试详情记录
        let success_retry_detail = RetryDetail {
            attempt,
            endpoint_id: endpoint.id.clone(),
            endpoint_name: endpoint.name.clone(),
            duration_ms: duration.as_millis() as u64,
            status_code: Some(status_code),
            error_message: None,
            timestamp: *timestamp,
        };
        
        // 记录日志
        let uri_parsed = uri.parse::<hyper::Uri>().unwrap_or_else(|_| hyper::Uri::from_static("/"));
        let log_entry = self.create_detailed_log_entry(
            &timestamp,
            &request_id,
            endpoint,
            method,
            &uri_parsed,
            headers,
            body_bytes,
            &response_headers,
            &response_bytes,
            &duration,
            false,
            input_tokens,
            output_tokens,
            cache_creation_tokens,
            cache_read_tokens,
            status_code,
            attempt,
            &[success_retry_detail],
        ).await;

        // 异步记录到数据库和统计
        let stats_result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.stats_collector.record_request(log_entry.clone())
        ).await;
        
        if let Err(_) = stats_result {
            eprintln!("Stats collection timeout");
        }

        // 先更新预日志状态为完成
        if let Err(e) = self.database.update_pre_log_status(
            &request_id,
            &RequestStatus::Completed,
            Some(&format!("Regular request completed successfully"))
        ) {
            eprintln!("⚠️ Failed to update regular request completed status: {:?}", e);
        }
        
        let database_clone = self.database.clone();
        let log_entry_clone = log_entry.clone();
        let request_id_clone = request_id.to_string();
        tokio::task::spawn_blocking(move || {
            if let Err(e) = database_clone.log_request_sync(&log_entry_clone) {
                eprintln!("Database logging error: {:?}", e);
            } else {
                // 最终日志记录成功后清理预日志
                if let Err(e) = database_clone.cleanup_pre_log(&request_id_clone) {
                    eprintln!("Failed to cleanup pre-log for regular request: {}", e);
                } else {
                    eprintln!("✅ Pre-log cleaned up successfully for regular request: {}", request_id_clone);
                }
            }
        });

        // 构建响应
        let mut response_builder = Response::builder().status(status_code);

        for (name, value) in response_headers.iter() {
            response_builder = response_builder.header(name, value);
        }

        response_builder
            .body(axum::body::Body::from(response_bytes.to_vec()))
            .map_err(|e| ProxyError::InternalError(format!("Failed to build response: {}", e)))
    }
}

/// 流式响应体包装器
pub struct StreamingResponseBody {
    inner: tokio_stream::wrappers::ReceiverStream<Result<Bytes, axum::Error>>,
}

impl StreamingResponseBody {
    pub fn new(
        response: reqwest::Response,
        database: Arc<crate::proxy::database::ProxyDatabase>,
        stats_collector: ProxyStatsCollector,
        endpoint: ProxyEndpoint,
        method: String,
        uri: String,
        body_bytes: Vec<u8>,
        start_time: Instant,
        request_id: String,
        timestamp: DateTime<Utc>,
        attempt: u32,
        status_code: u16,
        request_headers: HeaderMap,
        response_headers: HeaderMap,
        retry_details: Vec<crate::proxy::types::RetryDetail>,
        debug_mode: bool,
        global_network_proxy: Option<crate::proxy::types::NetworkProxyConfig>,
    ) -> Self {
        let (sender, receiver) = tokio::sync::mpsc::channel(1024);

        // 在后台任务中处理流式响应
        tokio::spawn(async move {
            use tokio_stream::StreamExt;
            use tokio::time::{Duration, interval, Instant as TokioInstant};
            
            let mut stream = response.bytes_stream();
            let mut accumulated_data = String::new();
            let mut accumulated_response_content = String::new();
            let mut input_tokens = 0u32;
            let mut output_tokens = 0u32;
            let mut cache_creation_tokens = 0u32;
            let mut cache_read_tokens = 0u32;
            let mut total_bytes = 0u64;
            let mut last_data_time = TokioInstant::now();
            let mut last_progress_update = TokioInstant::now();

            // 设置响应内容的最大记录长度（避免内存过载）
            const MAX_RESPONSE_CONTENT_LENGTH: usize = 50 * 1024 * 1024; // 50MB
            let mut content_truncated = false;

            // 创建10秒间隔的ping定时器
            let mut ping_interval = interval(Duration::from_secs(10));
            ping_interval.tick().await; // 跳过第一次立即触发

            // 创建5秒间隔的进度更新定时器
            let mut progress_interval = interval(Duration::from_secs(5));
            progress_interval.tick().await; // 跳过第一次立即触发

            loop {
                tokio::select! {
                    // 处理流数据
                    chunk_result = tokio_stream::StreamExt::next(&mut stream) => {
                        match chunk_result {
                            Some(Ok(chunk)) => {
                                last_data_time = TokioInstant::now();
                                total_bytes += chunk.len() as u64;
                                
                                // 累积数据用于解析SSE事件和记录响应内容
                                if let Ok(chunk_str) = std::str::from_utf8(&chunk) {
                                    accumulated_data.push_str(chunk_str);
                                    
                                    // 只在不超过最大长度时累积响应内容
                                    if !content_truncated && accumulated_response_content.len() + chunk_str.len() <= MAX_RESPONSE_CONTENT_LENGTH {
                                        accumulated_response_content.push_str(chunk_str);
                                    } else if !content_truncated {
                                        content_truncated = true;
                                        accumulated_response_content.push_str("\n[Content truncated due to size limit...]");
                                    }
                                    
                                    // 尝试解析token使用情况
                                    if let Some((input, output, cache_creation, cache_read)) = crate::proxy::utils::parse_sse_token_usage(&accumulated_data) {
                                        input_tokens = input;
                                        output_tokens = output;
                                        cache_creation_tokens = cache_creation;
                                        cache_read_tokens = cache_read;
                                    }
                                } else {
                                    // 对于二进制数据，记录为十六进制表示（但不作为错误处理）
                                    if !content_truncated {
                                        let hex_data = hex::encode(&chunk);
                                        let hex_display = if chunk.len() <= 64 {
                                            format!("[Binary data: {} bytes] {}", chunk.len(), hex_data)
                                        } else {
                                            format!("[Binary data: {} bytes] {}...", chunk.len(), &hex_data[..128])
                                        };
                                        
                                        if accumulated_response_content.len() + hex_display.len() <= MAX_RESPONSE_CONTENT_LENGTH {
                                            accumulated_response_content.push_str(&hex_display);
                                        } else {
                                            content_truncated = true;
                                            accumulated_response_content.push_str("\n[Content truncated due to size limit...]");
                                        }
                                    }
                                }

                                // 转发数据块给客户端
                                if sender.send(Ok(chunk)).await.is_err() {
                                    break;
                                }
                            }
                            Some(Err(e)) => {
                                eprintln!("Stream error: {}", e);
                                if !content_truncated {
                                    accumulated_response_content.push_str(&format!("[Stream error: {}]", e));
                                }
                                let _ = sender.send(Err(axum::Error::new(e))).await;
                                break;
                            }
                            None => {
                                // 流结束
                                break;
                            }
                        }
                    }
                    
                    // 处理ping保活
                    _ = ping_interval.tick() => {
                        // 如果超过10秒没有收到数据，发送ping
                        if last_data_time.elapsed() >= Duration::from_secs(10) {
                            let ping_data = "event: ping\ndata: {\"type\": \"ping\"}\n\n";
                            let ping_bytes = bytes::Bytes::from(ping_data);
                            
                            if sender.send(Ok(ping_bytes)).await.is_err() {
                                break;
                            }
                            
                            // 更新最后数据时间，避免频繁发送ping
                            last_data_time = TokioInstant::now();
                        }
                    }
                    
                    // 处理进度更新
                    _ = progress_interval.tick() => {
                        // 每5秒更新一次流式传输进度
                        if total_bytes > 0 && last_progress_update.elapsed() >= Duration::from_secs(5) {
                            // 更新预日志状态为流式传输中
                            if let Err(e) = database.update_pre_log_status(
                                &request_id,
                                &RequestStatus::Streaming { 
                                    endpoint_name: endpoint.name.clone(), 
                                    bytes_sent: total_bytes, 
                                    estimated_total: None 
                                },
                                Some(&format!("Streaming in progress: {} bytes transmitted", total_bytes))
                            ) {
                                eprintln!("⚠️ Failed to update streaming progress: {:?}", e);
                            }
                            last_progress_update = TokioInstant::now();
                        }
                    }
                }
            }

            // 流数据传输结束，但保持流式状态直到完全处理完成
            eprintln!("📡 Streaming data transmission completed for request {}, total bytes: {}", request_id, total_bytes);
            
            // 不立即更新为StreamingCompleted状态，而是在日志记录完成后才清理预日志

            // 客户端已断开或超时，现在记录详细日志
            let duration = start_time.elapsed();
            
            // 提取模型信息
            let model = if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&body_bytes) {
                json.get("model").and_then(|v| v.as_str()).map(|s| s.to_string())
            } else {
                None
            };
            
            // 序列化headers到JSON
            let headers_to_json = |headers: &HeaderMap| -> Option<String> {
                let mut headers_map = serde_json::Map::new();
                for (name, value) in headers.iter() {
                    if let Ok(value_str) = value.to_str() {
                        // 敏感信息脱敏
                        let display_value = if name.as_str().to_lowercase().contains("authorization") 
                            || name.as_str().to_lowercase().contains("token") 
                            || name.as_str().to_lowercase().contains("key") 
                            || name.as_str().to_lowercase().contains("cookie") {
                            format!("{}***", &value_str[..8.min(value_str.len())])
                        } else {
                            value_str.to_string()
                        };
                        headers_map.insert(name.to_string(), serde_json::Value::String(display_value));
                    }
                }
                serde_json::to_string(&headers_map).ok()
            };
            
            // 处理请求体内容
            let client_request_body = if debug_mode {
                // Debug模式：完整记录请求体
                if let Ok(body_str) = std::str::from_utf8(&body_bytes) {
                    Some(body_str.to_string())
                } else {
                    // 二进制数据显示十六进制格式
                    let hex_data = hex::encode(&body_bytes);
                    if body_bytes.len() <= 1024 {
                        Some(format!("Binary data ({} bytes): {}", body_bytes.len(), hex_data))
                    } else {
                        Some(format!("Binary data ({} bytes, showing first 1024 bytes): {}...", 
                            body_bytes.len(), &hex_data[..2048])) // 1024 bytes = 2048 hex chars
                    }
                }
            } else {
                // 非Debug模式：仅记录部分信息
                if let Ok(body_str) = std::str::from_utf8(&body_bytes) {
                    if let Ok(json_value) = serde_json::from_str::<serde_json::Value>(body_str) {
                        let mut summary = serde_json::Map::new();
                        if let Some(model) = json_value.get("model") {
                            summary.insert("model".to_string(), model.clone());
                        }
                        if let Some(stream) = json_value.get("stream") {
                            summary.insert("stream".to_string(), stream.clone());
                        }
                        summary.insert("content_length".to_string(), serde_json::Value::Number(body_bytes.len().into()));
                        Some(serde_json::to_string(&summary).unwrap_or_default())
                    } else {
                        Some(format!("Text content ({} bytes)", body_bytes.len()))
                    }
                } else {
                    // 二进制数据显示十六进制格式（非debug模式下显示较少）
                    let hex_data = hex::encode(&body_bytes);
                    if body_bytes.len() <= 256 {
                        Some(format!("Binary data ({} bytes): {}", body_bytes.len(), hex_data))
                    } else {
                        Some(format!("Binary data ({} bytes, showing first 256 bytes): {}...", 
                            body_bytes.len(), &hex_data[..512])) // 256 bytes = 512 hex chars
                    }
                }
            };
            
            // 为成功的流式请求创建第一次尝试的重试详情记录
            let success_retry_detail = if retry_details.is_empty() {
                vec![crate::proxy::types::RetryDetail {
                    attempt,
                    endpoint_id: endpoint.id.clone(),
                    endpoint_name: endpoint.name.clone(),
                    duration_ms: duration.as_millis() as u64,
                    status_code: Some(status_code),
                    error_message: None,
                    timestamp,
                }]
            } else {
                retry_details.clone()
            };
            
            // 序列化重试详情
            let retry_details_json = serde_json::to_string(&success_retry_detail).ok();
            
            // 构建负载均衡路径记录
            let load_balancing_path = if retry_details.is_empty() {
                Some(format!(
                    "✓ Streaming to endpoint: {} (priority: {}, weight: {}) - attempt 1 of 1",
                    endpoint.name, endpoint.priority, endpoint.weight
                ))
            } else {
                Some(format!(
                    "✓ Streaming to endpoint: {} (priority: {}, weight: {}) - attempt {} of {} (after {} retries)",
                    endpoint.name, endpoint.priority, endpoint.weight, attempt, attempt, retry_details.len()
                ))
            };
            
            // 获取实际使用的网络代理配置（优先使用端点级别，然后是全局）
            let effective_network_proxy = endpoint.network_proxy.as_ref()
                .or(global_network_proxy.as_ref());
            
            // 在创建日志条目前克隆request_id用于后续清理和日志输出
            let request_id_for_cleanup = request_id.clone();
            let request_id_for_log = request_id.clone();
            
            let log_entry = crate::proxy::types::ProxyLogEntry {
                timestamp,
                request_id,
                endpoint_id: endpoint.id,
                endpoint_name: endpoint.name.clone(),
                client_ip: "127.0.0.1".to_string(),
                method,
                path: uri,
                status_code,
                duration_ms: duration.as_millis() as u64,
                request_size: body_bytes.len() as u64,
                response_size: total_bytes,
                is_stream: true,
                input_tokens: if input_tokens > 0 { Some(input_tokens as u64) } else { None },
                output_tokens: if output_tokens > 0 { Some(output_tokens as u64) } else { None },
                cache_creation_input_tokens: if cache_creation_tokens > 0 { Some(cache_creation_tokens as u64) } else { None },
                cache_read_input_tokens: if cache_read_tokens > 0 { Some(cache_read_tokens as u64) } else { None },
                model,
                error_message: None,
                network_proxy_type: effective_network_proxy.map(|p| {
                    match &p.proxy_type {
                        crate::proxy::types::NetworkProxyType::Http => "HTTP".to_string(),
                        crate::proxy::types::NetworkProxyType::Https => "HTTPS".to_string(),
                        crate::proxy::types::NetworkProxyType::Socks5 => "SOCKS5".to_string(),
                    }
                }),
                attempt_count: attempt,
                load_balancing_path,
                client_request_headers: headers_to_json(&request_headers),
                client_request_body: client_request_body.clone(),
                server_request_headers: headers_to_json(&request_headers), // 转发的headers
                server_request_body: client_request_body, // 通常与客户端请求体相同
                server_response_headers: headers_to_json(&response_headers),
                server_response_body: if debug_mode {
                    // Debug模式：记录完整响应内容
                    if accumulated_response_content.is_empty() {
                        Some(format!("Empty streaming response ({} bytes)", total_bytes))
                    } else {
                        let content = if content_truncated {
                            format!("{}\n[Original size: {} bytes, content was truncated]", 
                                accumulated_response_content, total_bytes)
                        } else {
                            accumulated_response_content.clone()
                        };
                        Some(content)
                    }
                } else {
                    // 非Debug模式：记录摘要信息
                    if accumulated_response_content.len() > 1000 {
                        let truncation_info = if content_truncated {
                            format!(" [Truncated from {} bytes]", total_bytes)
                        } else {
                            String::new()
                        };
                        let cache_info = if cache_creation_tokens > 0 || cache_read_tokens > 0 {
                            format!(", cache_creation: {}, cache_read: {}", cache_creation_tokens, cache_read_tokens)
                        } else {
                            String::new()
                        };
                        Some(format!(
                            "Streaming response ({} bytes, {} input tokens, {} output tokens{}){}\nFirst 500 chars: {}\n...Last 200 chars: {}", 
                            total_bytes, 
                            input_tokens, 
                            output_tokens,
                            cache_info,
                            truncation_info,
                            &accumulated_response_content[..500.min(accumulated_response_content.len())],
                            &accumulated_response_content[accumulated_response_content.len().saturating_sub(200)..]
                        ))
                    } else {
                        let truncation_info = if content_truncated {
                            format!(" [Truncated from {} bytes]", total_bytes)
                        } else {
                            String::new()
                        };
                        let cache_info = if cache_creation_tokens > 0 || cache_read_tokens > 0 {
                            format!(", cache_creation: {}, cache_read: {}", cache_creation_tokens, cache_read_tokens)
                        } else {
                            String::new()
                        };
                        Some(format!(
                            "Streaming response ({} bytes, {} input tokens, {} output tokens{}){}: {}", 
                            total_bytes, input_tokens, output_tokens, cache_info, truncation_info, accumulated_response_content
                        ))
                    }
                },
                retry_details: retry_details_json,
                debug_mode,
            };

            // 先更新为流式传输完成状态
            let duration_so_far = start_time.elapsed();
            if let Err(e) = database.update_pre_log_status(
                &request_id_for_cleanup,
                &RequestStatus::StreamingCompleted { 
                    endpoint_name: endpoint.name.clone(), 
                    total_bytes, 
                    duration_ms: duration_so_far.as_millis() as u64 
                },
                Some(&format!("Streaming completed ({} bytes), finalizing logs", total_bytes))
            ) {
                eprintln!("⚠️ Failed to update streaming completed status: {:?}", e);
            }
            
            // 记录统计和日志
            let _ = stats_collector.record_request(log_entry.clone()).await;
            let _ = tokio::task::spawn_blocking(move || {
                if let Err(e) = database.log_request_sync(&log_entry) {
                    eprintln!("Database logging error for streaming request: {:?}", e);
                } else {
                    // 最终日志记录成功后才清理预日志
                    if let Err(e) = database.cleanup_pre_log(&request_id_for_cleanup) {
                        eprintln!("Failed to cleanup pre-log for streaming request: {}", e);
                    } else {
                        eprintln!("✅ Pre-log cleaned up successfully for streaming request: {}", request_id_for_cleanup);
                    }
                }
            }).await;
            
            // 流处理完成后关闭发送通道，确保流能正确结束
            drop(sender);
            eprintln!("✅ Streaming response completed and stream closed for request {}", request_id_for_log);
        });

        Self {
            inner: tokio_stream::wrappers::ReceiverStream::new(receiver),
        }
    }
}

impl Stream for StreamingResponseBody {
    type Item = Result<Bytes, axum::Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

/// 将流式响应转换为单个JSON响应的包装器
pub struct StreamingToJsonResponseBody {
    inner: tokio_stream::wrappers::ReceiverStream<Result<Bytes, axum::Error>>,
}

impl StreamingToJsonResponseBody {
    pub fn new(
        response: reqwest::Response,
        database: Arc<crate::proxy::database::ProxyDatabase>,
        stats_collector: ProxyStatsCollector,
        endpoint: ProxyEndpoint,
        method: String,
        uri: String,
        original_body_bytes: Vec<u8>,
        start_time: Instant,
        request_id: String,
        timestamp: DateTime<Utc>,
        attempt: u32,
        status_code: u16,
        request_headers: HeaderMap,
        response_headers: HeaderMap,
        debug_mode: bool,
        global_network_proxy: Option<crate::proxy::types::NetworkProxyConfig>,
    ) -> Self {
        let (sender, receiver) = tokio::sync::mpsc::channel(1);

        // 在后台任务中处理流式响应并转换为JSON
        tokio::spawn(async move {
            use tokio_stream::StreamExt;
            use tokio::time::{Duration, interval, Instant as TokioInstant};
            
            let mut stream = response.bytes_stream();
            let mut accumulated_data = String::new();
            let mut processed_offset = 0usize; // 跟踪已处理的数据偏移量
            let mut final_response = serde_json::json!({
                "id": "msg_unknown",
                "type": "message",
                "role": "assistant",
                "model": "claude-unknown",
                "content": [],
                "stop_reason": null,
                "stop_sequence": null,
                "usage": {
                    "input_tokens": 0,
                    "output_tokens": 0,
                    "cache_creation_input_tokens": 0,
                    "cache_read_input_tokens": 0,
                    "service_tier": "standard"
                }
            });
            
            let mut content_blocks = Vec::<serde_json::Value>::new();
            let mut current_text_content = String::new();
            let mut input_tokens = 0u32;
            let mut output_tokens = 0u32;
            let mut cache_creation_tokens = 0u32;
            let mut cache_read_tokens = 0u32;
            let mut total_bytes = 0u64;
            let mut conversion_successful = false;
            let mut last_data_time = TokioInstant::now();
            
            eprintln!("🔄 Starting SSE to JSON conversion for request {}", request_id);
            
            // 创建60秒超时定时器（用于检测长时间无数据的情况）
            let mut timeout_interval = interval(Duration::from_secs(60));
            timeout_interval.tick().await; // 跳过第一次立即触发
            
            // 处理所有流数据，带超时检测
            loop {
                tokio::select! {
                    // 处理流数据
                    chunk_result = tokio_stream::StreamExt::next(&mut stream) => {
                        match chunk_result {
                            Some(Ok(chunk)) => {
                                last_data_time = TokioInstant::now(); // 更新最后数据时间
                                total_bytes += chunk.len() as u64;
                                
                                if let Ok(chunk_str) = std::str::from_utf8(&chunk) {
                                    accumulated_data.push_str(chunk_str);
                                    
                                    // 解析SSE事件（使用改进版本避免重复处理）
                                    if let Some(events) = parse_sse_events(&accumulated_data, &mut processed_offset) {
                                        for event in events {
                                            match event.event_type.as_str() {
                                                "message_start" => {
                                                    if let Ok(data) = serde_json::from_str::<serde_json::Value>(&event.data) {
                                                        if let Some(message) = data.get("message") {
                                                            if let Some(id) = message.get("id") {
                                                                final_response["id"] = id.clone();
                                                            }
                                                            if let Some(model) = message.get("model") {
                                                                final_response["model"] = model.clone();
                                                            }
                                                            if let Some(usage) = message.get("usage") {
                                                                final_response["usage"] = usage.clone();
                                                                if let Some(input) = usage.get("input_tokens") {
                                                                    input_tokens = input.as_u64().unwrap_or(0) as u32;
                                                                }
                                                                if let Some(cache_creation) = usage.get("cache_creation_input_tokens") {
                                                                    cache_creation_tokens = cache_creation.as_u64().unwrap_or(0) as u32;
                                                                }
                                                                if let Some(cache_read) = usage.get("cache_read_input_tokens") {
                                                                    cache_read_tokens = cache_read.as_u64().unwrap_or(0) as u32;
                                                                }
                                                            }
                                                        }
                                                    }
                                                },
                                                "content_block_start" => {
                                                    if let Ok(data) = serde_json::from_str::<serde_json::Value>(&event.data) {
                                                        if let Some(content_block) = data.get("content_block") {
                                                            if content_block.get("type") == Some(&serde_json::Value::String("text".to_string())) {
                                                                current_text_content.clear();
                                                            }
                                                        }
                                                    }
                                                },
                                                "content_block_delta" => {
                                                    if let Ok(data) = serde_json::from_str::<serde_json::Value>(&event.data) {
                                                        if let Some(delta) = data.get("delta") {
                                                            if let Some(text) = delta.get("text") {
                                                                if let Some(text_str) = text.as_str() {
                                                                    current_text_content.push_str(text_str);
                                                                }
                                                            }
                                                        }
                                                    }
                                                },
                                                "content_block_stop" => {
                                                    if !current_text_content.is_empty() {
                                                        // 检查是否已经存在相同的内容块，避免重复
                                                        let content_text = current_text_content.clone();
                                                        let is_duplicate = content_blocks.iter().any(|block| {
                                                            block.get("text").and_then(|t| t.as_str()) == Some(&content_text)
                                                        });
                                                        
                                                        if !is_duplicate {
                                                            content_blocks.push(serde_json::json!({
                                                                "type": "text",
                                                                "text": content_text
                                                            }));
                                                        }
                                                        current_text_content.clear();
                                                    }
                                                },
                                                "message_delta" => {
                                                    if let Ok(data) = serde_json::from_str::<serde_json::Value>(&event.data) {
                                                        if let Some(delta) = data.get("delta") {
                                                            if let Some(stop_reason) = delta.get("stop_reason") {
                                                                final_response["stop_reason"] = stop_reason.clone();
                                                            }
                                                        }
                                                        if let Some(usage) = data.get("usage") {
                                                            // 提取 output_tokens (原有逻辑)
                                                            if let Some(output) = usage.get("output_tokens") {
                                                                output_tokens = output.as_u64().unwrap_or(0) as u32;
                                                            }
                                                            // 新增：如果 message_start 中 input_tokens 为 0 或不存在，则在 message_delta 中查找
                                                            if input_tokens == 0 {
                                                                if let Some(input) = usage.get("input_tokens") {
                                                                    input_tokens = input.as_u64().unwrap_or(0) as u32;
                                                                }
                                                            }
                                                            // 新增：如果 message_start 中 cache_read_input_tokens 为 0 或不存在，则在 message_delta 中查找
                                                            if cache_read_tokens == 0 {
                                                                if let Some(cache_read) = usage.get("cache_read_input_tokens") {
                                                                    cache_read_tokens = cache_read.as_u64().unwrap_or(0) as u32;
                                                                }
                                                            }
                                                            // 新增：也检查 cache_creation_input_tokens（虽然通常不会在 message_delta 中出现）
                                                            if cache_creation_tokens == 0 {
                                                                if let Some(cache_creation) = usage.get("cache_creation_input_tokens") {
                                                                    cache_creation_tokens = cache_creation.as_u64().unwrap_or(0) as u32;
                                                                }
                                                            }
                                                            // 更新usage对象
                                                            final_response["usage"]["output_tokens"] = serde_json::Value::Number(output_tokens.into());
                                                            final_response["usage"]["input_tokens"] = serde_json::Value::Number(input_tokens.into());
                                                            final_response["usage"]["cache_creation_input_tokens"] = serde_json::Value::Number(cache_creation_tokens.into());
                                                            final_response["usage"]["cache_read_input_tokens"] = serde_json::Value::Number(cache_read_tokens.into());
                                                        }
                                                    }
                                                },
                                                "message_stop" => {
                                                    conversion_successful = true;
                                                },
                                                "ping" => {
                                                    // 忽略ping事件
                                                },
                                                _ => {
                                                    // 其他事件类型，记录但不处理
                                                    eprintln!("📝 Unknown event type: {}", event.event_type);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Some(Err(e)) => {
                                eprintln!("❌ Stream error during conversion: {}", e);
                                break;
                            }
                            None => {
                                // 流结束，尝试解析任何剩余的数据
                                if let Some(events) = parse_sse_events(&accumulated_data, &mut processed_offset) {
                                    for event in events {
                                        match event.event_type.as_str() {
                                            "message_stop" => {
                                                conversion_successful = true;
                                                eprintln!("✅ Final message_stop event processed");
                                            },
                                            _ => {
                                                // 处理任何剩余的事件
                                                eprintln!("📝 Processing final event: {}", event.event_type);
                                            }
                                        }
                                    }
                                }
                                break;
                            }
                        }
                    }
                    
                    // 处理超时检测
                    _ = timeout_interval.tick() => {
                        // 检查是否超过60秒没有收到数据
                        if last_data_time.elapsed() >= Duration::from_secs(60) {
                            eprintln!("⏱️ SSE stream timeout after 60 seconds of inactivity for request {}", request_id);
                            break;
                        }
                        // 如果在60秒内有数据传输，继续等待
                    }
                }
            }
            
            // 完成内容组装 - 去重处理
            if !content_blocks.is_empty() {
                // 去重：如果存在相同文本的块，只保留一个
                let mut unique_blocks = Vec::new();
                let mut seen_texts = std::collections::HashSet::new();
                
                for block in content_blocks {
                    if let Some(text) = block.get("text").and_then(|t| t.as_str()) {
                        if !seen_texts.contains(text) {
                            seen_texts.insert(text.to_string());
                            unique_blocks.push(block);
                        }
                    } else {
                        // 非文本块直接添加
                        unique_blocks.push(block);
                    }
                }
                
                final_response["content"] = serde_json::Value::Array(unique_blocks);
            }
            
            // 更新最终的usage信息
            final_response["usage"]["input_tokens"] = serde_json::Value::Number(input_tokens.into());
            final_response["usage"]["output_tokens"] = serde_json::Value::Number(output_tokens.into());
            final_response["usage"]["cache_creation_input_tokens"] = serde_json::Value::Number(cache_creation_tokens.into());
            final_response["usage"]["cache_read_input_tokens"] = serde_json::Value::Number(cache_read_tokens.into());
            
            if conversion_successful {
                eprintln!("✅ SSE to JSON conversion completed successfully for request {}", request_id);
            } else {
                eprintln!("⚠️ SSE to JSON conversion may be incomplete for request {}", request_id);
            }
            
            // 发送转换后的JSON响应
            let json_bytes = match serde_json::to_vec_pretty(&final_response) {
                Ok(bytes) => bytes,
                Err(e) => {
                    eprintln!("❌ Failed to serialize final JSON response: {}", e);
                    format!("{{\"error\": \"Failed to convert streaming response to JSON: {}\"}}", e).into_bytes()
                }
            };
            
            // 记录详细的转换日志
            let duration = start_time.elapsed();
            let model = final_response.get("model").and_then(|v| v.as_str()).map(|s| s.to_string());
            
            // 在创建日志条目前克隆request_id用于后续清理和日志输出
            let request_id_for_cleanup = request_id.clone();
            let request_id_for_log = request_id.clone();
            
            // 创建日志条目，标识这是一个转换的请求
            let debug_mode_current = debug_mode;
            let headers_to_json = |headers: &HeaderMap| -> Option<String> {
                let mut headers_map = serde_json::Map::new();
                for (name, value) in headers.iter() {
                    if let Ok(value_str) = value.to_str() {
                        // 敏感信息脱敏
                        let display_value = if name.as_str().to_lowercase().contains("authorization") 
                            || name.as_str().to_lowercase().contains("token") 
                            || name.as_str().to_lowercase().contains("key") 
                            || name.as_str().to_lowercase().contains("cookie") {
                            format!("{}***", &value_str[..8.min(value_str.len())])
                        } else {
                            value_str.to_string()
                        };
                        headers_map.insert(name.to_string(), serde_json::Value::String(display_value));
                    }
                }
                serde_json::to_string(&headers_map).ok()
            };
            
            // 处理请求体内容（debug模式下完整记录，非debug模式下部分记录）
            let client_request_body = if debug_mode {
                // Debug模式：完整记录请求体
                if let Ok(body_str) = std::str::from_utf8(&original_body_bytes) {
                    Some(body_str.to_string())
                } else {
                    // 二进制数据显示十六进制格式
                    let hex_data = hex::encode(&original_body_bytes);
                    if original_body_bytes.len() <= 1024 {
                        Some(format!("Binary data ({} bytes): {}", original_body_bytes.len(), hex_data))
                    } else {
                        Some(format!("Binary data ({} bytes, showing first 1024 bytes): {}...", 
                            original_body_bytes.len(), &hex_data[..2048])) // 1024 bytes = 2048 hex chars
                    }
                }
            } else {
                // 非Debug模式：仅记录部分信息
                if let Ok(body_str) = std::str::from_utf8(&original_body_bytes) {
                    if let Ok(json_value) = serde_json::from_str::<serde_json::Value>(body_str) {
                        // 提取关键信息但不包含完整内容
                        let mut summary = serde_json::Map::new();
                        if let Some(model) = json_value.get("model") {
                            summary.insert("model".to_string(), model.clone());
                        }
                        if let Some(stream) = json_value.get("stream") {
                            summary.insert("stream".to_string(), stream.clone());
                        }
                        summary.insert("content_length".to_string(), serde_json::Value::Number(original_body_bytes.len().into()));
                        Some(serde_json::to_string(&summary).unwrap_or_default())
                    } else {
                        Some(format!("Text content ({} bytes)", original_body_bytes.len()))
                    }
                } else {
                    // 二进制数据显示十六进制格式（非debug模式下显示较少）
                    let hex_data = hex::encode(&original_body_bytes);
                    if original_body_bytes.len() <= 256 {
                        Some(format!("Binary data ({} bytes): {}", original_body_bytes.len(), hex_data))
                    } else {
                        Some(format!("Binary data ({} bytes, showing first 256 bytes): {}...", 
                            original_body_bytes.len(), &hex_data[..512])) // 256 bytes = 512 hex chars
                    }
                }
            };
            
            let log_entry = crate::proxy::types::ProxyLogEntry {
                timestamp,
                request_id,
                endpoint_id: endpoint.id,
                endpoint_name: endpoint.name.clone(),
                client_ip: "127.0.0.1".to_string(),
                method,
                path: uri,
                status_code,
                duration_ms: duration.as_millis() as u64,
                request_size: original_body_bytes.len() as u64,
                response_size: json_bytes.len() as u64,
                is_stream: false, // 客户端看到的是非流式响应
                input_tokens: if input_tokens > 0 { Some(input_tokens as u64) } else { None },
                output_tokens: if output_tokens > 0 { Some(output_tokens as u64) } else { None },
                cache_creation_input_tokens: if cache_creation_tokens > 0 { Some(cache_creation_tokens as u64) } else { None },
                cache_read_input_tokens: if cache_read_tokens > 0 { Some(cache_read_tokens as u64) } else { None },
                model,
                error_message: if conversion_successful { None } else { Some("SSE to JSON conversion may be incomplete".to_string()) },
                network_proxy_type: endpoint.network_proxy.as_ref()
                    .or(global_network_proxy.as_ref())
                    .map(|p| {
                        match &p.proxy_type {
                            crate::proxy::types::NetworkProxyType::Http => "HTTP".to_string(),
                            crate::proxy::types::NetworkProxyType::Https => "HTTPS".to_string(),
                            crate::proxy::types::NetworkProxyType::Socks5 => "SOCKS5".to_string(),
                        }
                    }),
                attempt_count: attempt,
                load_balancing_path: Some(format!(
                    "🔄 Converted streaming to non-streaming: {} (priority: {}, weight: {})",
                    endpoint.name, endpoint.priority, endpoint.weight
                )),
                client_request_headers: headers_to_json(&request_headers),
                client_request_body: client_request_body.clone(),
                server_request_headers: headers_to_json(&request_headers), // 转发的headers可能与客户端略有不同
                server_request_body: client_request_body, // 通常与客户端请求体相同
                server_response_headers: None, // 在转换过程中不记录服务器响应头
                server_response_body: if debug_mode {
                    Some(String::from_utf8_lossy(&json_bytes).to_string())
                } else {
                    Some(format!("Converted JSON response ({} bytes, {} input tokens, {} output tokens)", 
                        json_bytes.len(), input_tokens, output_tokens))
                },
                retry_details: None,
                debug_mode,
            };
            
            // 先更新预日志状态为完成
            if let Err(e) = database.update_pre_log_status(
                &request_id_for_cleanup,
                &RequestStatus::Completed,
                Some(&format!("SSE to JSON conversion completed successfully"))
            ) {
                eprintln!("⚠️ Failed to update conversion completed status: {:?}", e);
            }
            
            // 记录统计和日志
            let _ = stats_collector.record_request(log_entry.clone()).await;
            let _ = tokio::task::spawn_blocking(move || {
                if let Err(e) = database.log_request_sync(&log_entry) {
                    eprintln!("Database logging error for converted request: {:?}", e);
                } else {
                    // 最终日志记录成功后清理预日志
                    if let Err(e) = database.cleanup_pre_log(&request_id_for_cleanup) {
                        eprintln!("Failed to cleanup pre-log for converted request: {}", e);
                    } else {
                        eprintln!("✅ Pre-log cleaned up successfully for converted request: {}", request_id_for_cleanup);
                    }
                }
            }).await;
            
            // 发送最终的JSON响应
            if let Err(e) = sender.send(Ok(Bytes::from(json_bytes))).await {
                eprintln!("⚠️ Failed to send final JSON response: {}", e);
            }
            
            // 发送完成后关闭发送通道，确保流能正确结束
            drop(sender);
            eprintln!("✅ SSE to JSON conversion completed and stream closed for request {}", request_id_for_log);
        });

        Self {
            inner: tokio_stream::wrappers::ReceiverStream::new(receiver),
        }
    }
}

impl Stream for StreamingToJsonResponseBody {
    type Item = Result<Bytes, axum::Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

/// 解析SSE事件 - 改进版本，避免重复处理
#[derive(Debug)]
struct SseEvent {
    event_type: String,
    data: String,
}

fn parse_sse_events(data: &str, processed_offset: &mut usize) -> Option<Vec<SseEvent>> {
    let mut events = Vec::new();
    
    // 只处理新的数据（跳过已处理的部分）
    let new_data = if *processed_offset < data.len() {
        &data[*processed_offset..]
    } else {
        return None; // 没有新数据需要处理
    };
    
    let lines: Vec<&str> = new_data.lines().collect();
    let mut i = 0;
    let mut processed_bytes = 0;
    
    while i < lines.len() {
        if lines[i].starts_with("event: ") {
            let event_type = lines[i][7..].trim().to_string();
            i += 1;
            processed_bytes += lines[i-1].len() + 1; // +1 for newline
            
            if i < lines.len() && lines[i].starts_with("data: ") {
                let event_data = lines[i][6..].trim().to_string();
                events.push(SseEvent {
                    event_type,
                    data: event_data,
                });
                i += 1;
                processed_bytes += lines[i-1].len() + 1; // +1 for newline
                
                // 跳过空行
                while i < lines.len() && lines[i].is_empty() {
                    i += 1;
                    processed_bytes += lines[i-1].len() + 1; // +1 for newline
                }
            } else {
                i += 1;
                if i <= lines.len() {
                    processed_bytes += lines[i-1].len() + 1;
                }
            }
        } else {
            i += 1;
            if i <= lines.len() {
                processed_bytes += lines[i-1].len() + 1;
            }
        }
    }
    
    // 更新已处理的偏移量
    if !events.is_empty() {
        *processed_offset += processed_bytes;
    }
    
    if events.is_empty() {
        None
    } else {
        Some(events)
    }
}

/// 判断HTTP状态码是否需要重试
fn should_retry_status_code(status_code: u16) -> bool {
    match status_code {
        400..=499 => true,
        500..=599 => true,
        _ => false,
    }
}