// proxy/streaming_response_body.rs - 流式响应体包装器

use crate::proxy::database::ProxyDatabase;
use crate::proxy::stats_collector::ProxyStatsCollector;
use crate::proxy::types::*;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use futures_util::stream::Stream;
use hyper::HeaderMap;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;
use tokio_stream::wrappers::ReceiverStream;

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