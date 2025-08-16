// proxy/streaming_response.rs - 流式响应处理和转换逻辑

use crate::proxy::stats_collector::ProxyStatsCollector;
use crate::proxy::types::*;
use std::sync::Arc;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use futures_util::stream::Stream;
use hyper::HeaderMap;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Instant;

/// 流式响应转JSON响应体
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