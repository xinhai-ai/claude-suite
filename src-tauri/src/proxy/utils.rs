// proxy/utils.rs - 代理服务工具函数

use crate::proxy::types::*;
use std::fs;
use std::io::Write;
use base64::Engine;
use sha2::{Sha256, Digest};

/// 生成随机的 API Token (sk-开头格式)
pub fn generate_random_api_token() -> String {
    let uuid = uuid::Uuid::new_v4();
    let random_bytes = uuid.as_bytes();
    
    // 使用SHA256生成更长的token
    let mut hasher = Sha256::new();
    hasher.update(random_bytes);
    let hash_result = hasher.finalize();
    
    // 取前20字节进行base64编码，生成类似真实token的格式
    let token_bytes = &hash_result[..20];
    let base64_token = base64::engine::general_purpose::STANDARD_NO_PAD.encode(token_bytes);
    
    // 添加sk-前缀，符合Anthropic API token格式
    format!("sk-{}", base64_token)
}

/// 将token写入应用数据目录的本地文件
pub fn write_local_auth_token(app_data_dir: &std::path::Path, token: &str) -> Result<(), ProxyError> {
    let token_file_path = app_data_dir.join("local_proxy_token.txt");
    
    // 确保目录存在
    if let Some(parent) = token_file_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| ProxyError::InternalError(format!("Failed to create token directory: {}", e)))?;
    }
    
    // 写入token到文件
    let mut file = fs::File::create(&token_file_path)
        .map_err(|e| ProxyError::InternalError(format!("Failed to create token file: {}", e)))?;
    
    writeln!(file, "# 本地代理服务器生成的随机ANTHROPIC_AUTH_TOKEN")
        .map_err(|e| ProxyError::InternalError(format!("Failed to write token header: {}", e)))?;
    writeln!(file, "# 此token用于本地代理服务器的身份验证")
        .map_err(|e| ProxyError::InternalError(format!("Failed to write token comment: {}", e)))?;
    writeln!(file, "# 重启代理服务器时会重新生成")
        .map_err(|e| ProxyError::InternalError(format!("Failed to write token info: {}", e)))?;
    writeln!(file, "")
        .map_err(|e| ProxyError::InternalError(format!("Failed to write newline: {}", e)))?;
    writeln!(file, "ANTHROPIC_AUTH_TOKEN={}", token)
        .map_err(|e| ProxyError::InternalError(format!("Failed to write token: {}", e)))?;
    
    println!("📝 Generated local proxy auth token: {} (written to: {:?})", 
             token[..12].to_string() + "***", token_file_path);
    
    Ok(())
}

/// 检测请求是否为流式传输
pub fn detect_streaming_request(body: &[u8]) -> Result<bool, serde_json::Error> {
    let json: serde_json::Value = serde_json::from_slice(body)?;
    Ok(json.get("stream").and_then(|v| v.as_bool()).unwrap_or(false))
}

/// 优化请求body结构 - 将system键置于messages键前方，并为system最后一个元素添加cache_control
pub fn optimize_request_body(body: &[u8]) -> Result<Vec<u8>, serde_json::Error> {
    let mut json: serde_json::Value = serde_json::from_slice(body)?;
    
    if let Some(obj) = json.as_object_mut() {
        // 如果存在system键，重新排序并优化
        if obj.contains_key("system") {
            let mut system_value = obj.remove("system");
            let messages_value = obj.remove("messages");
            let model_value = obj.remove("model");

            // 处理system值 - 如果是数组，为最后一个元素添加cache_control
            if let Some(system_array) = system_value.as_mut().and_then(|v| v.as_array_mut()) {
                if let Some(last_element) = system_array.last_mut() {
                    if let Some(last_obj) = last_element.as_object_mut() {
                        // 为最后一个元素添加cache_control字段
                        let cache_control = serde_json::json!({
                            "type": "ephemeral"
                        });
                        last_obj.insert("cache_control".to_string(), cache_control);
                    }
                }
            }

            // 创建新的有序map
            let mut new_obj = serde_json::Map::new();
            // 只有当model值不为空时才重新插入
            if let Some(model) = model_value {
                match model {
                    serde_json::Value::String(s) if !s.is_empty() => {
                        new_obj.insert("model".to_string(), serde_json::Value::String(s));
                    },
                    serde_json::Value::String(_) => {
                        // 空字符串不插入
                    },
                    serde_json::Value::Number(_) => {
                        new_obj.insert("model".to_string(), model);
                    },
                    _ => {
                        // null或其他无效值不插入
                    }
                }
            }
            // 加入优化后的system键
            if let Some(system) = system_value {
                new_obj.insert("system".to_string(), system);
            }
            
            // 加入messages键
            if let Some(messages) = messages_value {
                new_obj.insert("messages".to_string(), messages);
            }
            
            // 加入其他所有键
            for (key, value) in obj.iter() {
                new_obj.insert(key.clone(), value.clone());
            }
            
            *obj = new_obj;
        }
    }
    
    serde_json::to_vec(&json)
}

/// 解析SSE流中的token使用情况，返回 (input_tokens, output_tokens, cache_creation_tokens, cache_read_tokens)
pub fn parse_sse_token_usage(sse_data: &str) -> Option<(u32, u32, u32, u32)> {
    let mut input_tokens = 0u32;
    let mut output_tokens = 0u32;
    let mut cache_creation_tokens = 0u32;
    let mut cache_read_tokens = 0u32;

    for line in sse_data.lines() {
        if line.starts_with("data: ") {
            let data_content = &line[6..]; // 跳过 "data: "
            
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(data_content) {
                // 检查事件类型
                if let Some(event_type) = json.get("type").and_then(|v| v.as_str()) {
                    match event_type {
                        "message_start" => {
                            // 处理 message_start 事件中的 usage 信息
                            if let Some(message) = json.get("message") {
                                if let Some(usage) = message.get("usage") {
                                    if let Some(input) = usage.get("input_tokens").and_then(|t| t.as_u64()) {
                                        input_tokens = input as u32;
                                    }
                                    if let Some(output) = usage.get("output_tokens").and_then(|t| t.as_u64()) {
                                        output_tokens = output as u32;
                                    }
                                    if let Some(cache_creation) = usage.get("cache_creation_input_tokens").and_then(|t| t.as_u64()) {
                                        cache_creation_tokens = cache_creation as u32;
                                    }
                                    if let Some(cache_read) = usage.get("cache_read_input_tokens").and_then(|t| t.as_u64()) {
                                        cache_read_tokens = cache_read as u32;
                                    }
                                }
                            }
                        }
                        "message_delta" => {
                            // 处理 message_delta 事件中的所有 token 信息
                            if let Some(usage) = json.get("usage") {
                                // 提取 output_tokens (原有逻辑)
                                if let Some(output) = usage.get("output_tokens").and_then(|t| t.as_u64()) {
                                    output_tokens = output as u32;
                                }
                                // 新增：如果 message_start 中 input_tokens 为 0 或不存在，则在 message_delta 中查找
                                if input_tokens == 0 {
                                    if let Some(input) = usage.get("input_tokens").and_then(|t| t.as_u64()) {
                                        input_tokens = input as u32;
                                    }
                                }
                                // 新增：如果 message_start 中 cache_read_input_tokens 为 0 或不存在，则在 message_delta 中查找
                                if cache_read_tokens == 0 {
                                    if let Some(cache_read) = usage.get("cache_read_input_tokens").and_then(|t| t.as_u64()) {
                                        cache_read_tokens = cache_read as u32;
                                    }
                                }
                                // 新增：也检查 cache_creation_input_tokens（虽然通常不会在 message_delta 中出现）
                                if cache_creation_tokens == 0 {
                                    if let Some(cache_creation) = usage.get("cache_creation_input_tokens").and_then(|t| t.as_u64()) {
                                        cache_creation_tokens = cache_creation as u32;
                                    }
                                }
                            }
                        }
                        _ => {} // 忽略其他事件类型
                    }
                }
            }
        }
    }

    // 如果有任何非零值，返回结果
    if input_tokens > 0 || output_tokens > 0 || cache_creation_tokens > 0 || cache_read_tokens > 0 {
        Some((input_tokens, output_tokens, cache_creation_tokens, cache_read_tokens))
    } else {
        None
    }
}

/// 从Claude API响应中提取Token使用量
pub fn extract_token_usage(response_body: &[u8]) -> Result<(u32, u32), serde_json::Error> {
    let json: serde_json::Value = serde_json::from_slice(response_body)?;
    
    let input_tokens = json
        .get("usage")
        .and_then(|u| u.get("input_tokens"))
        .and_then(|t| t.as_u64())
        .unwrap_or(0) as u32;
        
    let output_tokens = json
        .get("usage")
        .and_then(|u| u.get("output_tokens"))
        .and_then(|t| t.as_u64())
        .unwrap_or(0) as u32;
    
    Ok((input_tokens, output_tokens))
}

/// 生成请求ID
pub fn generate_request_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// 格式化运行时间
pub fn format_uptime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    
    if hours > 0 {
        format!("{}h {}m {}s", hours, minutes, secs)
    } else if minutes > 0 {
        format!("{}m {}s", minutes, secs)
    } else {
        format!("{}s", secs)
    }
}