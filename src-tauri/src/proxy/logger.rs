// proxy/logger.rs - 日志记录器

use crate::proxy::types::*;
use crate::proxy::database::ProxyDatabase;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::sync::RwLock;
use std::collections::VecDeque;
use chrono::{DateTime, Utc};

/// 异步日志记录器
pub struct ProxyLogger {
    /// 数据库连接
    database: Arc<ProxyDatabase>,
    /// 异步日志发送器
    log_sender: mpsc::UnboundedSender<ProxyLogEntry>,
    /// 内存缓冲区（用于实时查看最近日志）
    buffer: Arc<RwLock<VecDeque<ProxyLogEntry>>>,
}

impl ProxyLogger {
    const BUFFER_SIZE: usize = 1000; // 内存中保留最近1000条日志

    pub async fn new(database: Arc<ProxyDatabase>) -> Result<Self, ProxyError> {
        let (log_sender, mut log_receiver) = mpsc::unbounded_channel::<ProxyLogEntry>();
        let buffer = Arc::new(RwLock::new(VecDeque::with_capacity(Self::BUFFER_SIZE)));
        
        // 克隆引用用于后台任务
        let db_clone = Arc::clone(&database);
        let buffer_clone = Arc::clone(&buffer);

        // 启动后台日志处理任务——直接调用log_request_sync
        tokio::spawn(async move {
            while let Some(log_entry) = log_receiver.recv().await {
                // 直接同步写入数据库，避免跨async边界的Send问题
                if let Err(e) = db_clone.log_request_sync(&log_entry) {
                    eprintln!("Failed to write log to database: {}", e);
                }

                // 更新内存缓冲区
                {
                    let mut buffer = buffer_clone.write().await;
                    buffer.push_back(log_entry.clone());
                    
                    // 保持缓冲区大小
                    if buffer.len() > Self::BUFFER_SIZE {
                        buffer.pop_front();
                    }
                }

                // 输出到控制台（用于调试）
                println!("Proxy Log: {} {} - Status: {} - {}ms", 
                    log_entry.method,
                    log_entry.path,
                    log_entry.status_code,
                    log_entry.duration_ms
                );
            }
        });

        Ok(Self {
            database,
            log_sender,
            buffer,
        })
    }
    
    /// 记录日志条目
    pub async fn log(&self, entry: ProxyLogEntry) -> Result<(), ProxyError> {
        // 发送到后台处理任务
        self.log_sender.send(entry)
            .map_err(|e| ProxyError::InternalError(format!("Failed to send log entry: {}", e)))?;
        Ok(())
    }

    /// 批量记录多个日志条目
    pub async fn log_batch(&self, entries: Vec<ProxyLogEntry>) -> Result<(), ProxyError> {
        for entry in entries {
            self.log(entry).await?;
        }
        Ok(())
    }

    /// 获取最近的日志条目（从内存缓冲区）
    pub async fn get_recent_logs(&self, limit: usize) -> Vec<ProxyLogEntry> {
        let buffer = self.buffer.read().await;
        buffer.iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }

    /// 获取指定时间范围内的日志（从数据库）
    pub async fn get_logs_in_range(
        &self,
        start_time: DateTime<Utc>,
        end_time: DateTime<Utc>,
        limit: Option<u32>,
        offset: Option<u32>
    ) -> Result<Vec<ProxyLogEntry>, ProxyError> {
        let filter = ProxyLogFilter {
            endpoint_id: None,
            endpoint_name: None,
            success_only: None,
            time_range: None, // 我们将使用自定义的时间范围查询
            method: None,
            status_code_min: None,
            status_code_max: None,
            has_errors: None,
            min_duration: None,
            max_duration: None,
            search_text: None,
            model: None,
            debug_mode_only: None,
            retry_count_min: None,
            retry_count_max: None,
            exclude_model: None,
        };

        // 这里简化实现，实际上应该在数据库中实现更精确的时间范围查询
        self.database.get_logs(
            limit.unwrap_or(100),
            offset.unwrap_or(0),
            Some(filter)
        ).await
    }

    /// 获取特定端点的日志
    pub async fn get_logs_by_endpoint(
        &self,
        endpoint_id: String,
        limit: u32,
        offset: u32
    ) -> Result<Vec<ProxyLogEntry>, ProxyError> {
        let filter = ProxyLogFilter {
            endpoint_id: Some(endpoint_id),
            endpoint_name: None,
            success_only: None,
            time_range: Some("24h".to_string()),
            method: None,
            status_code_min: None,
            status_code_max: None,
            has_errors: None,
            min_duration: None,
            max_duration: None,
            search_text: None,
            model: None,
            debug_mode_only: None,
            retry_count_min: None,
            retry_count_max: None,
            exclude_model: None,
        };

        self.database.get_logs(limit, offset, Some(filter)).await
    }

    /// 获取失败的日志条目
    pub async fn get_failed_logs(&self, limit: u32, offset: u32) -> Result<Vec<ProxyLogEntry>, ProxyError> {
        let filter = ProxyLogFilter {
            endpoint_id: None,
            endpoint_name: None,
            success_only: Some(false),
            time_range: Some("24h".to_string()),
            method: None,
            status_code_min: None,
            status_code_max: None,
            has_errors: None,
            min_duration: None,
            max_duration: None,
            search_text: None,
            model: None,
            debug_mode_only: None,
            retry_count_min: None,
            retry_count_max: None,
            exclude_model: None,
        };

        self.database.get_logs(limit, offset, Some(filter)).await
    }

    /// 导出日志到文件
    pub async fn export_logs(
        &self,
        format: LogExportFormat,
        time_range: String,
        file_path: String
    ) -> Result<String, ProxyError> {
        let format_str = match format {
            LogExportFormat::Json => "json",
            LogExportFormat::Csv => "csv",
            LogExportFormat::Text => "txt",
        };

        self.database.export_logs(format_str.to_string(), time_range, file_path).await
    }

    /// 清理旧日志
    pub async fn cleanup_old_logs(&self, days_to_keep: u32) -> Result<u64, ProxyError> {
        self.database.cleanup_old_logs(days_to_keep).await
    }

    /// 获取日志统计信息
    pub async fn get_log_stats(&self) -> Result<LogStats, ProxyError> {
        let db_stats = self.database.get_database_stats().await?;
        let buffer_size = {
            let buffer = self.buffer.read().await;
            buffer.len()
        };

        Ok(LogStats {
            total_logs: db_stats.total_logs,
            buffer_size: buffer_size as u64,
            oldest_log_timestamp: db_stats.oldest_log_timestamp,
            newest_log_timestamp: db_stats.newest_log_timestamp,
        })
    }

    /// 搜索日志（基于内容）
    pub async fn search_logs(
        &self,
        query: String,
        limit: u32,
        offset: u32
    ) -> Result<Vec<ProxyLogEntry>, ProxyError> {
        // 首先从内存缓冲区搜索
        let buffer_results = {
            let buffer = self.buffer.read().await;
            buffer.iter()
                .filter(|entry| 
                    entry.path.contains(&query) ||
                    entry.method.contains(&query) ||
                    entry.endpoint_id.contains(&query) ||
                    entry.error_message.as_ref().map_or(false, |e| e.contains(&query))
                )
                .cloned()
                .collect::<Vec<_>>()
        };

        // 如果缓冲区结果不足，从数据库获取更多
        if buffer_results.len() < limit as usize {
            // 这里简化实现，实际上应该在数据库层面实现全文搜索
            let db_results = self.database.get_logs(limit, offset, None).await?;
            let filtered_db_results: Vec<ProxyLogEntry> = db_results.into_iter()
                .filter(|entry| 
                    entry.path.contains(&query) ||
                    entry.method.contains(&query) ||
                    entry.endpoint_id.contains(&query) ||
                    entry.error_message.as_ref().map_or(false, |e| e.contains(&query))
                )
                .collect();
            
            return Ok(filtered_db_results);
        }

        Ok(buffer_results.into_iter().take(limit as usize).collect())
    }
}

/// 日志导出格式
#[derive(Debug, Clone)]
pub enum LogExportFormat {
    Json,
    Csv,
    Text,
}

/// 日志统计信息
#[derive(Debug, Clone, serde::Serialize)]
pub struct LogStats {
    pub total_logs: u64,
    pub buffer_size: u64,
    pub oldest_log_timestamp: Option<String>,
    pub newest_log_timestamp: Option<String>,
}