// proxy/database.rs - 代理专用数据库操作

use crate::proxy::types::*;
use crate::proxy::config::{ProxyConfig, LocalProxyConfig};
use crate::proxy::constants::{DATABASE_NAME, app_dirs::APP_DATA_DIR_NAME};
use rusqlite::{Connection, params, OptionalExtension};
use std::sync::{Arc, Mutex};
use chrono::{DateTime, Utc, Duration};
use serde_json;

/// 代理数据库操作
pub struct ProxyDatabase {
    connection: Arc<Mutex<Connection>>,
}

impl ProxyDatabase {
    pub async fn new(db_path: Option<&str>) -> Result<Self, ProxyError> {
        let db_path = match db_path {
            Some(path) => path.to_string(),
            None => {
                // 默认使用应用数据目录
                let app_data_dir = dirs::data_dir()
                    .ok_or_else(|| ProxyError::DatabaseError("Cannot find app data directory".to_string()))?
                    .join(APP_DATA_DIR_NAME);
                
                // 确保目录存在
                std::fs::create_dir_all(&app_data_dir)
                    .map_err(|e| ProxyError::DatabaseError(format!("Failed to create app data directory: {}", e)))?;
                
                app_data_dir
                    .join(DATABASE_NAME)
                    .to_string_lossy()
                    .to_string()
            }
        };
        
        let conn = Connection::open(&db_path)
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to open database at {}: {}", db_path, e)))?;
        
        let db = Self {
            connection: Arc::new(Mutex::new(conn)),
        };

        // 初始化数据库表
        db.init_tables().await?;
        Ok(db)
    }

    /// 初始化数据库表和迁移
    async fn init_tables(&self) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        // 首先检查是否存在proxy_logs表
        let table_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='proxy_logs'",
            [],
            |row| row.get(0)
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to check table existence: {}", e)))?;

        let is_new_database = table_exists == 0;

        if is_new_database {
            // 新数据库，创建完整的表结构
            self.create_new_tables(&conn)?;
        } else {
            // 现有数据库，执行迁移
            self.migrate_existing_tables(&conn)?;
        }

        // 创建索引
        self.create_indexes(&conn)?;

        // 创建全文搜索表
        self.create_fts_table(&conn)?;

        Ok(())
    }

    /// 创建新表（用于新数据库）
    fn create_new_tables(&self, conn: &Connection) -> Result<(), ProxyError> {
        // 创建完整的代理日志表
        conn.execute(
            "CREATE TABLE proxy_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                request_id TEXT NOT NULL,
                endpoint_id TEXT NOT NULL,
                endpoint_name TEXT NOT NULL,
                client_ip TEXT NOT NULL,
                method TEXT NOT NULL,
                path TEXT NOT NULL,
                status_code INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                request_size INTEGER NOT NULL DEFAULT 0,
                response_size INTEGER NOT NULL DEFAULT 0,
                is_stream INTEGER NOT NULL DEFAULT 0,
                input_tokens INTEGER,
                output_tokens INTEGER,
                cache_creation_input_tokens INTEGER,
                cache_read_input_tokens INTEGER,
                model TEXT,
                error_message TEXT,
                network_proxy_type TEXT,
                attempt_count INTEGER NOT NULL DEFAULT 1,
                load_balancing_path TEXT,
                client_request_headers TEXT,
                client_request_body TEXT,
                server_request_headers TEXT,
                server_request_body TEXT,
                server_response_headers TEXT,
                server_response_body TEXT,
                retry_details TEXT,
                debug_mode INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create proxy_logs table: {}", e)))?;

        // 创建代理配置表
        conn.execute(
            "CREATE TABLE proxy_config (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                enabled INTEGER NOT NULL DEFAULT 0,
                host TEXT NOT NULL DEFAULT '127.0.0.1',
                port INTEGER NOT NULL DEFAULT 3128,
                skip_local_auth INTEGER NOT NULL DEFAULT 0,
                load_balancing_strategy TEXT NOT NULL DEFAULT 'priority',
                retry_attempts INTEGER NOT NULL DEFAULT 2,
                logging_enabled INTEGER NOT NULL DEFAULT 1,
                logging_level TEXT NOT NULL DEFAULT 'info',
                max_file_size_mb INTEGER NOT NULL DEFAULT 10,
                retention_days INTEGER NOT NULL DEFAULT 7,
                global_network_proxy_config TEXT,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create proxy_config table: {}", e)))?;

        // 创建代理端点表
        conn.execute(
            "CREATE TABLE proxy_endpoints (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                url TEXT NOT NULL,
                api_key TEXT NOT NULL DEFAULT '',
                priority INTEGER NOT NULL DEFAULT 10,
                weight INTEGER NOT NULL DEFAULT 100,
                timeout_ms INTEGER NOT NULL DEFAULT 30000,
                enabled INTEGER NOT NULL DEFAULT 1,
                network_proxy_config TEXT,
                auth_config TEXT,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create proxy_endpoints table: {}", e)))?;

        // 插入默认代理配置
        conn.execute(
            "INSERT INTO proxy_config (
                id, enabled, host, port, skip_local_auth, 
                load_balancing_strategy, retry_attempts,
                logging_enabled, logging_level, max_file_size_mb, retention_days
            ) VALUES (1, 0, '127.0.0.1', 3128, 0, 'priority', 2, 1, 'info', 10, 7)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert default proxy config: {}", e)))?;

        // 创建端点统计表
        conn.execute(
            "CREATE TABLE endpoint_stats (
                endpoint_id TEXT PRIMARY KEY,
                total_requests INTEGER DEFAULT 0,
                successful_requests INTEGER DEFAULT 0,
                failed_requests INTEGER DEFAULT 0,
                total_input_tokens INTEGER DEFAULT 0,
                total_output_tokens INTEGER DEFAULT 0,
                total_cost REAL DEFAULT 0.0,
                average_response_time REAL DEFAULT 0.0,
                last_used TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create endpoint_stats table: {}", e)))?;

        // 创建日志配置表
        conn.execute(
            "CREATE TABLE log_config (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                max_entries INTEGER NOT NULL DEFAULT 100000,
                cleanup_batch_size INTEGER NOT NULL DEFAULT 1000,
                auto_cleanup_enabled INTEGER NOT NULL DEFAULT 1,
                cleanup_threshold_percent INTEGER NOT NULL DEFAULT 90,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create log_config table: {}", e)))?;

        // 创建预日志表（请求开始时立即记录）
        conn.execute(
            "CREATE TABLE pre_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                request_id TEXT UNIQUE NOT NULL,
                timestamp TEXT NOT NULL,
                client_ip TEXT NOT NULL,
                method TEXT NOT NULL,
                path TEXT NOT NULL,
                is_stream INTEGER NOT NULL DEFAULT 0,
                client_request_headers TEXT,
                client_request_body TEXT,
                model TEXT,
                status TEXT NOT NULL DEFAULT 'received',
                status_details TEXT,
                debug_mode INTEGER NOT NULL DEFAULT 0,
                status_updates TEXT,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create pre_logs table: {}", e)))?;

        // 为预日志表创建索引
        conn.execute(
            "CREATE INDEX idx_pre_logs_request_id ON pre_logs(request_id)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create index on pre_logs.request_id: {}", e)))?;

        conn.execute(
            "CREATE INDEX idx_pre_logs_timestamp ON pre_logs(timestamp)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create index on pre_logs.timestamp: {}", e)))?;

        // 插入默认配置
        conn.execute(
            "INSERT INTO log_config (id, max_entries, cleanup_batch_size, auto_cleanup_enabled, cleanup_threshold_percent) 
             VALUES (1, 100000, 1000, 1, 90)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert default log config: {}", e)))?;

        // 创建预日志表
        conn.execute(
            "CREATE TABLE pre_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                request_id TEXT UNIQUE NOT NULL,
                timestamp TEXT NOT NULL,
                client_ip TEXT NOT NULL,
                method TEXT NOT NULL,
                path TEXT NOT NULL,
                is_stream INTEGER NOT NULL DEFAULT 0,
                client_request_headers TEXT,
                client_request_body TEXT,
                model TEXT,
                status TEXT NOT NULL DEFAULT 'received',
                status_details TEXT,
                debug_mode INTEGER NOT NULL DEFAULT 0,
                status_updates TEXT,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create pre_logs table: {}", e)))?;

        // 创建预日志表索引
        conn.execute(
            "CREATE INDEX idx_pre_logs_request_id ON pre_logs(request_id)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create pre_logs index: {}", e)))?;

        conn.execute(
            "CREATE INDEX idx_pre_logs_timestamp ON pre_logs(timestamp)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create pre_logs timestamp index: {}", e)))?;
        
        Ok(())
    }

    /// 迁移现有表（用于升级现有数据库）
    fn migrate_existing_tables(&self, conn: &Connection) -> Result<(), ProxyError> {
        
        // 检查并添加缺少的列
        let missing_columns = self.get_missing_columns(conn)?;
        
        for column in missing_columns {
            let alter_sql = match column.as_str() {
                // 基础列
                "request_id" => "ALTER TABLE proxy_logs ADD COLUMN request_id TEXT NOT NULL DEFAULT ''",
                "duration_ms" => "ALTER TABLE proxy_logs ADD COLUMN duration_ms INTEGER NOT NULL DEFAULT 0",
                "request_size" => "ALTER TABLE proxy_logs ADD COLUMN request_size INTEGER NOT NULL DEFAULT 0",
                "response_size" => "ALTER TABLE proxy_logs ADD COLUMN response_size INTEGER NOT NULL DEFAULT 0",
                "is_stream" => "ALTER TABLE proxy_logs ADD COLUMN is_stream INTEGER NOT NULL DEFAULT 0",
                "input_tokens" => "ALTER TABLE proxy_logs ADD COLUMN input_tokens INTEGER",
                "output_tokens" => "ALTER TABLE proxy_logs ADD COLUMN output_tokens INTEGER",
                "model" => "ALTER TABLE proxy_logs ADD COLUMN model TEXT",
                "error_message" => "ALTER TABLE proxy_logs ADD COLUMN error_message TEXT",
                "network_proxy_type" => "ALTER TABLE proxy_logs ADD COLUMN network_proxy_type TEXT",
                // 增强列
                "endpoint_name" => "ALTER TABLE proxy_logs ADD COLUMN endpoint_name TEXT NOT NULL DEFAULT 'Unknown Endpoint'",
                "attempt_count" => "ALTER TABLE proxy_logs ADD COLUMN attempt_count INTEGER NOT NULL DEFAULT 1",
                "load_balancing_path" => "ALTER TABLE proxy_logs ADD COLUMN load_balancing_path TEXT",
                "client_request_headers" => "ALTER TABLE proxy_logs ADD COLUMN client_request_headers TEXT",
                "client_request_body" => "ALTER TABLE proxy_logs ADD COLUMN client_request_body TEXT",
                "server_request_headers" => "ALTER TABLE proxy_logs ADD COLUMN server_request_headers TEXT",
                "server_request_body" => "ALTER TABLE proxy_logs ADD COLUMN server_request_body TEXT",
                "server_response_headers" => "ALTER TABLE proxy_logs ADD COLUMN server_response_headers TEXT",
                "server_response_body" => "ALTER TABLE proxy_logs ADD COLUMN server_response_body TEXT",
                "retry_details" => "ALTER TABLE proxy_logs ADD COLUMN retry_details TEXT",
                "debug_mode" => "ALTER TABLE proxy_logs ADD COLUMN debug_mode INTEGER NOT NULL DEFAULT 0",
                // 新增缓存token字段
                "cache_creation_input_tokens" => "ALTER TABLE proxy_logs ADD COLUMN cache_creation_input_tokens INTEGER",
                "cache_read_input_tokens" => "ALTER TABLE proxy_logs ADD COLUMN cache_read_input_tokens INTEGER",
                _ => continue,
            };
            
            conn.execute(alter_sql, [])
                .map_err(|e| ProxyError::DatabaseError(format!("Failed to add column {}: {}", column, e)))?;
            
            println!("➕ Added missing column: {}", column);
        }
        
        // 创建其他表如果不存在
        conn.execute(
            "CREATE TABLE IF NOT EXISTS proxy_config (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                enabled INTEGER NOT NULL DEFAULT 0,
                host TEXT NOT NULL DEFAULT '127.0.0.1',
                port INTEGER NOT NULL DEFAULT 3128,
                skip_local_auth INTEGER NOT NULL DEFAULT 0,
                load_balancing_strategy TEXT NOT NULL DEFAULT 'priority',
                retry_attempts INTEGER NOT NULL DEFAULT 2,
                logging_enabled INTEGER NOT NULL DEFAULT 1,
                logging_level TEXT NOT NULL DEFAULT 'info',
                max_file_size_mb INTEGER NOT NULL DEFAULT 10,
                retention_days INTEGER NOT NULL DEFAULT 7,
                global_network_proxy_config TEXT,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create proxy_config table: {}", e)))?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS proxy_endpoints (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                url TEXT NOT NULL,
                api_key TEXT NOT NULL DEFAULT '',
                priority INTEGER NOT NULL DEFAULT 10,
                weight INTEGER NOT NULL DEFAULT 100,
                timeout_ms INTEGER NOT NULL DEFAULT 30000,
                enabled INTEGER NOT NULL DEFAULT 1,
                network_proxy_config TEXT,
                auth_config TEXT,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create proxy_endpoints table: {}", e)))?;
        
        // 插入默认配置（如果不存在）
        conn.execute(
            "INSERT OR IGNORE INTO proxy_config (
                id, enabled, host, port, skip_local_auth, 
                load_balancing_strategy, retry_attempts,
                logging_enabled, logging_level, max_file_size_mb, retention_days
            ) VALUES (1, 0, '127.0.0.1', 3128, 0, 'priority', 2, 1, 'info', 10, 7)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert default proxy config: {}", e)))?;
        
        conn.execute(
            "CREATE TABLE IF NOT EXISTS endpoint_stats (
                endpoint_id TEXT PRIMARY KEY,
                total_requests INTEGER DEFAULT 0,
                successful_requests INTEGER DEFAULT 0,
                failed_requests INTEGER DEFAULT 0,
                total_input_tokens INTEGER DEFAULT 0,
                total_output_tokens INTEGER DEFAULT 0,
                total_cost REAL DEFAULT 0.0,
                average_response_time REAL DEFAULT 0.0,
                last_used TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create endpoint_stats table: {}", e)))?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS log_config (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                max_entries INTEGER NOT NULL DEFAULT 100000,
                cleanup_batch_size INTEGER NOT NULL DEFAULT 1000,
                auto_cleanup_enabled INTEGER NOT NULL DEFAULT 1,
                cleanup_threshold_percent INTEGER NOT NULL DEFAULT 90,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create log_config table: {}", e)))?;

        // 插入默认配置（如果不存在）
        conn.execute(
            "INSERT OR IGNORE INTO log_config (id, max_entries, cleanup_batch_size, auto_cleanup_enabled, cleanup_threshold_percent) 
             VALUES (1, 100000, 1000, 1, 90)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert default log config: {}", e)))?;
        
        Ok(())
    }
    
    /// 确保所有必需的列都存在
    fn ensure_columns_exist(&self, conn: &Connection) -> Result<(), ProxyError> {
        let missing_columns = self.get_missing_columns(conn)?;
        
        if !missing_columns.is_empty() {
            println!("🔄 Detected missing columns during query, applying emergency migration...");
            
            for column in missing_columns {
                let alter_sql = match column.as_str() {
                    "cache_creation_input_tokens" => "ALTER TABLE proxy_logs ADD COLUMN cache_creation_input_tokens INTEGER",
                    "cache_read_input_tokens" => "ALTER TABLE proxy_logs ADD COLUMN cache_read_input_tokens INTEGER",
                    _ => continue, // 只处理缓存token字段的紧急迁移
                };
                
                match conn.execute(alter_sql, []) {
                    Ok(_) => println!("✅ Emergency migration: Added column {}", column),
                    Err(e) => {
                        if e.to_string().contains("duplicate column name") {
                            println!("ℹ️  Column '{}' already exists", column);
                        } else {
                            return Err(ProxyError::DatabaseError(format!("Emergency migration failed for {}: {}", column, e)));
                        }
                    }
                }
            }
        }
        
        // 检查并创建预日志表（如果不存在）
        let pre_logs_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='pre_logs'",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        if pre_logs_exists == 0 {
            // 创建预日志表
            conn.execute(
                "CREATE TABLE pre_logs (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    request_id TEXT UNIQUE NOT NULL,
                    timestamp TEXT NOT NULL,
                    client_ip TEXT NOT NULL,
                    method TEXT NOT NULL,
                    path TEXT NOT NULL,
                    is_stream INTEGER NOT NULL DEFAULT 0,
                    client_request_headers TEXT,
                    client_request_body TEXT,
                    model TEXT,
                    status TEXT NOT NULL DEFAULT 'received',
                    status_details TEXT,
                    debug_mode INTEGER NOT NULL DEFAULT 0,
                    status_updates TEXT,
                    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                )",
                [],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create pre_logs table: {}", e)))?;

            // 创建预日志表索引
            conn.execute(
                "CREATE INDEX idx_pre_logs_request_id ON pre_logs(request_id)",
                [],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create pre_logs index: {}", e)))?;

            conn.execute(
                "CREATE INDEX idx_pre_logs_timestamp ON pre_logs(timestamp)",
                [],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create pre_logs timestamp index: {}", e)))?;
            
            println!("✅ Created pre_logs table and indexes during migration");
        }
        
        Ok(())
    }
    fn get_missing_columns(&self, conn: &Connection) -> Result<Vec<String>, ProxyError> {
        // 包含所有基础列和增强列
        let expected_columns = vec![
            // 基础列（早期版本可能缺少）
            "request_id", "duration_ms", "request_size", "response_size", "is_stream",
            "input_tokens", "output_tokens", "model", "error_message", "network_proxy_type",
            // 增强列（后期版本添加）
            "endpoint_name", "attempt_count", "load_balancing_path",
            "client_request_headers", "client_request_body", 
            "server_request_headers", "server_request_body",
            "server_response_headers", "server_response_body",
            "retry_details", "debug_mode",
            // 缓存token列（最新添加）
            "cache_creation_input_tokens", "cache_read_input_tokens"
        ];
        
        let mut existing_columns = Vec::new();
        let mut stmt = conn.prepare("PRAGMA table_info(proxy_logs)")
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare PRAGMA statement: {}", e)))?;
        
        let column_rows = stmt.query_map([], |row| {
            Ok(row.get::<_, String>(1)?) // column name is at index 1
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query table info: {}", e)))?;
        
        for column_result in column_rows {
            if let Ok(column_name) = column_result {
                existing_columns.push(column_name);
            }
        }
        
        let missing: Vec<String> = expected_columns.into_iter()
            .filter(|col| !existing_columns.contains(&col.to_string()))
            .map(|col| col.to_string())
            .collect();
            
        Ok(missing)
    }

    /// 创建索引
    fn create_indexes(&self, conn: &Connection) -> Result<(), ProxyError> {
        // 创建基本索引
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_proxy_logs_timestamp ON proxy_logs(timestamp)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create timestamp index: {}", e)))?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_proxy_logs_endpoint ON proxy_logs(endpoint_id)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create endpoint index: {}", e)))?;

        // 只在列存在时创建索引
        let column_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('proxy_logs') WHERE name='endpoint_name'",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        if column_exists > 0 {
            conn.execute(
                "CREATE INDEX IF NOT EXISTS idx_proxy_logs_endpoint_name ON proxy_logs(endpoint_name)",
                [],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create endpoint_name index: {}", e)))?;
        }

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_proxy_logs_status ON proxy_logs(status_code)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create status index: {}", e)))?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_proxy_logs_method ON proxy_logs(method)",
            [],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create method index: {}", e)))?;

        // 检查debug_mode列是否存在
        let debug_column_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('proxy_logs') WHERE name='debug_mode'",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        if debug_column_exists > 0 {
            conn.execute(
                "CREATE INDEX IF NOT EXISTS idx_proxy_logs_debug ON proxy_logs(debug_mode)",
                [],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create debug_mode index: {}", e)))?;
        }

        // 检查duration_ms列是否存在
        let duration_column_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('proxy_logs') WHERE name='duration_ms'",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        if duration_column_exists > 0 {
            conn.execute(
                "CREATE INDEX IF NOT EXISTS idx_proxy_logs_duration ON proxy_logs(duration_ms)",
                [],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create duration index: {}", e)))?;
        }

        // 检查request_id列是否存在
        let request_id_column_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('proxy_logs') WHERE name='request_id'",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        if request_id_column_exists > 0 {
            conn.execute(
                "CREATE INDEX IF NOT EXISTS idx_proxy_logs_request_id ON proxy_logs(request_id)",
                [],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create request_id index: {}", e)))?;
        }

        Ok(())
    }

    /// 创建全文搜索表
    fn create_fts_table(&self, conn: &Connection) -> Result<(), ProxyError> {
        // 先检查FTS表是否已经存在
        let fts_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='proxy_logs_fts'",
            [],
            |row| row.get(0)
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to check FTS table existence: {}", e)))?;

        if fts_exists == 0 {
            // 先检查所需列是否存在
            let required_columns = ["endpoint_name", "client_request_body", "server_response_body"];
            let mut missing_columns = Vec::new();
            
            for column in &required_columns {
                let column_exists: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('proxy_logs') WHERE name=?1",
                    [column],
                    |row| row.get(0)
                ).unwrap_or(0);
                
                if column_exists == 0 {
                    missing_columns.push(*column);
                }
            }
            
            if missing_columns.is_empty() {
                // 创建全文搜索虚拟表
                conn.execute(
                    "CREATE VIRTUAL TABLE proxy_logs_fts USING fts5(
                        request_id, endpoint_name, method, path, model, error_message,
                        client_request_body, server_response_body,
                        content='proxy_logs',
                        content_rowid='id'
                    )",
                    [],
                ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create FTS table: {}", e)))?;

                // 创建FTS触发器
                conn.execute(
                    "CREATE TRIGGER IF NOT EXISTS proxy_logs_ai AFTER INSERT ON proxy_logs BEGIN
                        INSERT INTO proxy_logs_fts(rowid, request_id, endpoint_name, method, path, model, error_message, client_request_body, server_response_body)
                        VALUES (new.id, new.request_id, new.endpoint_name, new.method, new.path, new.model, new.error_message, new.client_request_body, new.server_response_body);
                    END",
                    [],
                ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create FTS insert trigger: {}", e)))?;

                conn.execute(
                    "CREATE TRIGGER IF NOT EXISTS proxy_logs_ad AFTER DELETE ON proxy_logs BEGIN
                        INSERT INTO proxy_logs_fts(proxy_logs_fts, rowid, request_id, endpoint_name, method, path, model, error_message, client_request_body, server_response_body)
                        VALUES('delete', old.id, old.request_id, old.endpoint_name, old.method, old.path, old.model, old.error_message, old.client_request_body, old.server_response_body);
                    END",
                    [],
                ).map_err(|e| ProxyError::DatabaseError(format!("Failed to create FTS delete trigger: {}", e)))?;
                
            } else {
                println!("⚠️  Skipping FTS table creation - missing columns: {:?}", missing_columns);
            }
        }

        Ok(())
    }

    /// 记录代理请求日志
    pub async fn log_request(&self, log_entry: &ProxyLogEntry) -> Result<(), ProxyError> {
        // 只在一个scope内使用数据库连接，避免跨async边界
        {
            let conn = self.connection.lock()
                .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

            // 先检查是否需要清理旧日志
            let config = self.get_log_config(&conn)?;
            
            if config.auto_cleanup_enabled {
                // 检查当前日志数量
                let count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM proxy_logs",
                    [],
                    |row| row.get(0)
                ).map_err(|e| ProxyError::DatabaseError(format!("Failed to count logs: {}", e)))?;

                let threshold = (config.max_entries * config.cleanup_threshold_percent as u64) / 100;
                
                if count as u64 > threshold {
                    // 执行清理，保留最新的max_entries条记录
                    let delete_count = count as u64 - config.max_entries;
                    
                    println!("🧹 Auto-cleaning {} old log entries (current: {}, max: {})", 
                             delete_count, count, config.max_entries);
                    
                    conn.execute(
                        "DELETE FROM proxy_logs WHERE id IN (
                            SELECT id FROM proxy_logs ORDER BY timestamp ASC LIMIT ?1
                        )",
                        params![delete_count as i64],
                    ).map_err(|e| ProxyError::DatabaseError(format!("Failed to cleanup logs: {}", e)))?;
                    
                    // 执行VACUUM以回收空间
                    conn.execute("VACUUM", [])
                        .map_err(|e| ProxyError::DatabaseError(format!("Failed to vacuum database: {}", e)))?;
                }
            }

            conn.execute(
                "INSERT INTO proxy_logs (
                    timestamp, request_id, endpoint_id, endpoint_name, client_ip, method, path, 
                    status_code, duration_ms, request_size, response_size, is_stream,
                    input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens, 
                    model, error_message, network_proxy_type,
                    attempt_count, load_balancing_path, client_request_headers, client_request_body,
                    server_request_headers, server_request_body, server_response_headers, 
                    server_response_body, retry_details, debug_mode
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)",
                params![
                    log_entry.timestamp.to_rfc3339(),
                    log_entry.request_id,
                    log_entry.endpoint_id,
                    log_entry.endpoint_name,
                    log_entry.client_ip,
                    log_entry.method,
                    log_entry.path,
                    log_entry.status_code,
                    log_entry.duration_ms as i64,
                    log_entry.request_size as i64,
                    log_entry.response_size as i64,
                    if log_entry.is_stream { 1 } else { 0 },
                    log_entry.input_tokens.map(|x| x as i64),
                    log_entry.output_tokens.map(|x| x as i64),
                    log_entry.cache_creation_input_tokens.map(|x| x as i64),
                    log_entry.cache_read_input_tokens.map(|x| x as i64),
                    log_entry.model,
                    log_entry.error_message,
                    log_entry.network_proxy_type,
                    log_entry.attempt_count as i64,
                    log_entry.load_balancing_path,
                    log_entry.client_request_headers,
                    log_entry.client_request_body,
                    log_entry.server_request_headers,
                    log_entry.server_request_body,
                    log_entry.server_response_headers,
                    log_entry.server_response_body,
                    log_entry.retry_details,
                    if log_entry.debug_mode { 1 } else { 0 }
                ],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert log entry: {}", e)))?;
        } // connection lock released here

        Ok(())
    }

    /// 同步记录代理请求日志（避免Send trait问题）
    pub fn log_request_sync(&self, log_entry: &ProxyLogEntry) -> Result<(), ProxyError> {
        // 只在一个scope内使用数据库连接
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        // 先检查是否需要清理旧日志
        let config = self.get_log_config(&conn)?;
        
        if config.auto_cleanup_enabled {
            // 检查当前日志数量
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM proxy_logs",
                [],
                |row| row.get(0)
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to count logs: {}", e)))?;

            let threshold = (config.max_entries * config.cleanup_threshold_percent as u64) / 100;
            
            if count as u64 > threshold {
                // 执行清理，保留最新的max_entries条记录
                let delete_count = count as u64 - config.max_entries;
                
                println!("🧹 Auto-cleaning {} old log entries (current: {}, max: {})", 
                         delete_count, count, config.max_entries);
                
                conn.execute(
                    "DELETE FROM proxy_logs WHERE id IN (
                        SELECT id FROM proxy_logs ORDER BY timestamp ASC LIMIT ?1
                    )",
                    params![delete_count as i64],
                ).map_err(|e| ProxyError::DatabaseError(format!("Failed to cleanup logs: {}", e)))?;
                
                // 执行VACUUM以回收空间
                conn.execute("VACUUM", [])
                    .map_err(|e| ProxyError::DatabaseError(format!("Failed to vacuum database: {}", e)))?;
                    
                println!("✅ Log cleanup completed, removed {} entries", delete_count);
            }
        }

        conn.execute(
            "INSERT INTO proxy_logs (
                timestamp, request_id, endpoint_id, endpoint_name, client_ip, method, path, 
                status_code, duration_ms, request_size, response_size, is_stream,
                input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens, 
                model, error_message, network_proxy_type,
                attempt_count, load_balancing_path, client_request_headers, client_request_body,
                server_request_headers, server_request_body, server_response_headers, 
                server_response_body, retry_details, debug_mode
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)",
            params![
                log_entry.timestamp.to_rfc3339(),
                log_entry.request_id,
                log_entry.endpoint_id,
                log_entry.endpoint_name,
                log_entry.client_ip,
                log_entry.method,
                log_entry.path,
                log_entry.status_code,
                log_entry.duration_ms as i64,
                log_entry.request_size as i64,
                log_entry.response_size as i64,
                if log_entry.is_stream { 1 } else { 0 },
                log_entry.input_tokens.map(|x| x as i64),
                log_entry.output_tokens.map(|x| x as i64),
                log_entry.cache_creation_input_tokens.map(|x| x as i64),
                log_entry.cache_read_input_tokens.map(|x| x as i64),
                log_entry.model,
                log_entry.error_message,
                log_entry.network_proxy_type,
                log_entry.attempt_count as i64,
                log_entry.load_balancing_path,
                log_entry.client_request_headers,
                log_entry.client_request_body,
                log_entry.server_request_headers,
                log_entry.server_request_body,
                log_entry.server_response_headers,
                log_entry.server_response_body,
                log_entry.retry_details,
                if log_entry.debug_mode { 1 } else { 0 }
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert log entry: {}", e)))?;

        Ok(())
    }

    /// 获取日志配置
    fn get_log_config(&self, conn: &Connection) -> Result<LogDatabaseConfig, ProxyError> {
        let row = conn.query_row(
            "SELECT max_entries, cleanup_batch_size, auto_cleanup_enabled, cleanup_threshold_percent FROM log_config WHERE id = 1",
            [],
            |row| {
                Ok(LogDatabaseConfig {
                    max_entries: row.get::<_, i64>(0)? as u64,
                    cleanup_batch_size: row.get::<_, i64>(1)? as u32,
                    auto_cleanup_enabled: row.get::<_, i64>(2)? == 1,
                    cleanup_threshold_percent: row.get::<_, i64>(3)? as u8,
                })
            }
        ).optional()
         .map_err(|e| ProxyError::DatabaseError(format!("Failed to query log config: {}", e)))?;

        Ok(row.unwrap_or(LogDatabaseConfig {
            max_entries: 100000,
            cleanup_batch_size: 1000,
            auto_cleanup_enabled: true,
            cleanup_threshold_percent: 90,
        }))
    }

    /// 更新日志配置
    pub async fn update_log_config(&self, config: &LogDatabaseConfig) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        conn.execute(
            "INSERT OR REPLACE INTO log_config (id, max_entries, cleanup_batch_size, auto_cleanup_enabled, cleanup_threshold_percent, updated_at) 
             VALUES (1, ?1, ?2, ?3, ?4, datetime('now'))",
            params![
                config.max_entries as i64,
                config.cleanup_batch_size as i64,
                if config.auto_cleanup_enabled { 1 } else { 0 },
                config.cleanup_threshold_percent as i64
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to update log config: {}", e)))?;

        Ok(())
    }

    /// 更新端点统计信息（内部方法）
    fn update_endpoint_stats_internal(
        &self, 
        conn: &Connection, 
        endpoint_id: &str, 
        log_entry: &ProxyLogEntry
    ) -> Result<(), ProxyError> {
        let now = Utc::now().to_rfc3339();

        // 首先尝试插入新记录
        conn.execute(
            "INSERT OR IGNORE INTO endpoint_stats (
                endpoint_id, created_at, updated_at
            ) VALUES (?1, ?2, ?3)",
            params![endpoint_id, now, now],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert endpoint stats: {}", e)))?;

        // 更新统计信息
        let success_increment = if log_entry.error_message.is_none() { 1 } else { 0 };
        let failure_increment = if log_entry.error_message.is_none() { 0 } else { 1 };

        conn.execute(
            "UPDATE endpoint_stats SET
                total_requests = total_requests + 1,
                successful_requests = successful_requests + ?1,
                failed_requests = failed_requests + ?2,
                total_input_tokens = total_input_tokens + ?3,
                total_output_tokens = total_output_tokens + ?4,
                total_cost = total_cost + ?5,
                average_response_time = (
                    (average_response_time * (total_requests - 1) + ?6) / total_requests
                ),
                last_used = ?7,
                updated_at = ?8
            WHERE endpoint_id = ?9",
            params![
                success_increment,
                failure_increment,
                log_entry.input_tokens.unwrap_or(0) as i64,
                log_entry.output_tokens.unwrap_or(0) as i64,
                0.0, // estimated_cost - we don't have this field anymore
                log_entry.duration_ms as f64,
                log_entry.timestamp.to_rfc3339(),
                now,
                endpoint_id
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to update endpoint stats: {}", e)))?;

        Ok(())
    }
    
    pub async fn get_usage_stats(&self, time_range: Option<String>) -> Result<ProxyUsageStats, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let time_range_str = time_range.unwrap_or_else(|| "24h".to_string());
        let cutoff_time = self.parse_time_range(&time_range_str)?;

        // 获取总体统计
        let mut stmt = conn.prepare(
            "SELECT 
                COUNT(*) as total_requests,
                SUM(CASE WHEN error_message IS NULL THEN 1 ELSE 0 END) as successful_requests,
                SUM(CASE WHEN error_message IS NOT NULL THEN 1 ELSE 0 END) as failed_requests,
                COALESCE(SUM(input_tokens), 0) as total_input_tokens,
                COALESCE(SUM(output_tokens), 0) as total_output_tokens,
                0.0 as total_cost,
                AVG(duration_ms) as avg_response_time
            FROM proxy_logs 
            WHERE timestamp >= ?1"
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare stats query: {}", e)))?;

        let row = stmt.query_row(params![cutoff_time.to_rfc3339()], |row| {
            Ok((
                row.get::<_, i64>(0)? as u64,
                row.get::<_, i64>(1)? as u64,
                row.get::<_, i64>(2)? as u64,
                row.get::<_, i64>(3)? as u64,
                row.get::<_, i64>(4)? as u64,
                row.get::<_, f64>(5)?,
                row.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
            ))
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to get stats: {}", e)))?;

        let (total_requests, successful_requests, failed_requests, 
             total_input_tokens, total_output_tokens, total_cost, avg_response_time) = row;

        // 获取端点统计分布
        let endpoint_breakdown = self.get_endpoint_breakdown(&conn, &cutoff_time)?;

        // 获取按小时分布
        let hourly_breakdown = self.get_hourly_breakdown(&conn, &cutoff_time)?;

        // 获取模型统计分布
        let model_breakdown = self.get_model_breakdown(&conn, &cutoff_time)?;

        Ok(ProxyUsageStats {
            time_range: time_range_str,
            total_requests,
            successful_requests,
            failed_requests,
            total_input_tokens,
            total_output_tokens,
            estimated_cost: total_cost,
            average_response_time: avg_response_time,
            endpoint_breakdown,
            hourly_breakdown,
            model_breakdown,
        })
    }

    /// 获取端点统计分布
    fn get_endpoint_breakdown(&self, conn: &Connection, cutoff_time: &DateTime<Utc>) -> Result<Vec<EndpointUsageStats>, ProxyError> {
        let mut stmt = conn.prepare(
            "SELECT 
                endpoint_id,
                endpoint_name,
                COUNT(*) as requests,
                SUM(CASE WHEN error_message IS NULL THEN 1 ELSE 0 END) as successful,
                0.0 as cost,
                AVG(duration_ms) as avg_time
            FROM proxy_logs 
            WHERE timestamp >= ?1
            GROUP BY endpoint_id, endpoint_name
            ORDER BY requests DESC"
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare endpoint breakdown query: {}", e)))?;

        let rows = stmt.query_map(params![cutoff_time.to_rfc3339()], |row| {
            Ok(EndpointUsageStats {
                endpoint_id: row.get(0)?,
                endpoint_name: row.get(1)?,
                requests: row.get::<_, i64>(2)? as u64,
                successful_requests: row.get::<_, i64>(3)? as u64,
                estimated_cost: row.get::<_, f64>(4)?,
                average_response_time: row.get::<_, Option<f64>>(5)?.unwrap_or(0.0),
            })
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query endpoint breakdown: {}", e)))?;

        let mut breakdown = Vec::new();
        for row in rows {
            breakdown.push(row.map_err(|e| ProxyError::DatabaseError(format!("Failed to process endpoint row: {}", e)))?);
        }

        Ok(breakdown)
    }

    /// 获取按小时统计分布
    fn get_hourly_breakdown(&self, conn: &Connection, cutoff_time: &DateTime<Utc>) -> Result<Vec<HourlyUsageStats>, ProxyError> {
        let mut stmt = conn.prepare(
            "SELECT 
                strftime('%Y-%m-%d %H:00:00', timestamp) as hour,
                COUNT(*) as requests,
                COALESCE(SUM(input_tokens), 0) as tokens,
                0.0 as cost
            FROM proxy_logs 
            WHERE timestamp >= ?1
            GROUP BY hour
            ORDER BY hour"
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare hourly breakdown query: {}", e)))?;

        let rows = stmt.query_map(params![cutoff_time.to_rfc3339()], |row| {
            Ok(HourlyUsageStats {
                hour: row.get(0)?,
                requests: row.get::<_, i64>(1)? as u64,
                tokens: row.get::<_, i64>(2)? as u64,
                cost: row.get::<_, f64>(3)?,
            })
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query hourly breakdown: {}", e)))?;

        let mut breakdown = Vec::new();
        for row in rows {
            breakdown.push(row.map_err(|e| ProxyError::DatabaseError(format!("Failed to process hourly row: {}", e)))?);
        }

        Ok(breakdown)
    }

    /// 获取模型统计分布
    fn get_model_breakdown(&self, conn: &Connection, cutoff_time: &DateTime<Utc>) -> Result<Vec<ModelUsageStats>, ProxyError> {
        let mut stmt = conn.prepare(
            "SELECT 
                COALESCE(model, 'unknown') as model,
                COUNT(*) as requests,
                COALESCE(SUM(input_tokens), 0) as input_tokens,
                COALESCE(SUM(output_tokens), 0) as output_tokens,
                0.0 as cost
            FROM proxy_logs 
            WHERE timestamp >= ?1
            GROUP BY model
            ORDER BY requests DESC"
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare model breakdown query: {}", e)))?;

        let rows = stmt.query_map(params![cutoff_time.to_rfc3339()], |row| {
            Ok(ModelUsageStats {
                model: row.get(0)?,
                requests: row.get::<_, i64>(1)? as u64,
                input_tokens: row.get::<_, i64>(2)? as u64,
                output_tokens: row.get::<_, i64>(3)? as u64,
                cost: row.get::<_, f64>(4)?,
            })
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query model breakdown: {}", e)))?;

        let mut breakdown = Vec::new();
        for row in rows {
            breakdown.push(row.map_err(|e| ProxyError::DatabaseError(format!("Failed to process model row: {}", e)))?);
        }

        Ok(breakdown)
    }

    /// 解析时间范围字符串
    fn parse_time_range(&self, time_range: &str) -> Result<DateTime<Utc>, ProxyError> {
        let now = Utc::now();
        let duration = match time_range {
            "1h" => Duration::hours(1),
            "24h" | "1d" => Duration::hours(24),
            "7d" => Duration::days(7),
            "30d" => Duration::days(30),
            _ => Duration::hours(24), // 默认24小时
        };
        Ok(now - duration)
    }
    
    /// 获取日志总数
    pub async fn get_logs_count(
        &self,
        filter: Option<ProxyLogFilter>,
    ) -> Result<u64, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let mut query = "SELECT COUNT(*) FROM proxy_logs".to_string();
        let mut conditions = Vec::new();
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(f) = &filter {
            if let Some(endpoint_id) = &f.endpoint_id {
                conditions.push("endpoint_id = ?".to_string());
                params_vec.push(Box::new(endpoint_id.clone()));
            }
            
            if let Some(endpoint_name) = &f.endpoint_name {
                conditions.push("endpoint_name LIKE ?".to_string());
                params_vec.push(Box::new(format!("%{}%", endpoint_name)));
            }

            if let Some(success) = f.success_only {
                if success {
                    conditions.push("error_message IS NULL".to_string());
                } else {
                    conditions.push("error_message IS NOT NULL".to_string());
                }
            }

            if let Some(method) = &f.method {
                conditions.push("method = ?".to_string());
                params_vec.push(Box::new(method.clone()));
            }

            if let Some(min_code) = f.status_code_min {
                conditions.push("status_code >= ?".to_string());
                params_vec.push(Box::new(min_code as i64));
            }

            if let Some(max_code) = f.status_code_max {
                conditions.push("status_code <= ?".to_string());
                params_vec.push(Box::new(max_code as i64));
            }

            if let Some(has_errors) = f.has_errors {
                if has_errors {
                    conditions.push("error_message IS NOT NULL".to_string());
                } else {
                    conditions.push("error_message IS NULL".to_string());
                }
            }

            if let Some(min_duration) = f.min_duration {
                conditions.push("duration_ms >= ?".to_string());
                params_vec.push(Box::new(min_duration as i64));
            }

            if let Some(max_duration) = f.max_duration {
                conditions.push("duration_ms <= ?".to_string());
                params_vec.push(Box::new(max_duration as i64));
            }

            if let Some(model) = &f.model {
                conditions.push("model = ?".to_string());
                params_vec.push(Box::new(model.clone()));
            }

            if let Some(exclude_model) = &f.exclude_model {
                conditions.push("(model IS NULL OR model != ?)".to_string());
                params_vec.push(Box::new(exclude_model.clone()));
            }

            if let Some(debug_only) = f.debug_mode_only {
                conditions.push(format!("debug_mode = {}", if debug_only { 1 } else { 0 }));
            }

            if let Some(min_retry) = f.retry_count_min {
                conditions.push("attempt_count >= ?".to_string());
                params_vec.push(Box::new(min_retry as i64));
            }

            if let Some(max_retry) = f.retry_count_max {
                conditions.push("attempt_count <= ?".to_string());
                params_vec.push(Box::new(max_retry as i64));
            }

            // 全文搜索支持
            if let Some(search_text) = &f.search_text {
                if !search_text.trim().is_empty() {
                    // 使用FTS进行搜索
                    query = format!(
                        "SELECT COUNT(*) FROM proxy_logs p 
                         INNER JOIN proxy_logs_fts fts ON p.id = fts.rowid 
                         WHERE proxy_logs_fts MATCH ?"
                    );
                    params_vec.insert(0, Box::new(search_text.clone()));
                }
            }

            if let Some(time_range) = &f.time_range {
                let cutoff_time = self.parse_time_range(time_range)?;
                conditions.push("timestamp >= ?".to_string());
                params_vec.push(Box::new(cutoff_time.to_rfc3339()));
            }
        }

        // 如果没有使用FTS搜索，添加WHERE条件
        if !query.contains("proxy_logs_fts MATCH") && !conditions.is_empty() {
            query.push_str(" WHERE ");
            query.push_str(&conditions.join(" AND "));
        } else if query.contains("proxy_logs_fts MATCH") && !conditions.is_empty() {
            query.push_str(" AND ");
            query.push_str(&conditions.join(" AND "));
        }

        let mut stmt = conn.prepare(&query)
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare count query: {}", e)))?;

        // 构建参数
        let final_params: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();

        let count: i64 = stmt.query_row(final_params.as_slice(), |row| {
            row.get(0)
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to get logs count: {}", e)))?;

        Ok(count as u64)
    }
    
    pub async fn get_logs(
        &self,
        limit: u32,
        offset: u32,
        filter: Option<ProxyLogFilter>,
    ) -> Result<Vec<ProxyLogEntry>, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        // 在查询前确保所有列都存在
        self.ensure_columns_exist(&conn)?;

        let mut query = "SELECT 
            timestamp, request_id, endpoint_id, endpoint_name, client_ip, method, path,
            status_code, duration_ms, request_size, response_size, is_stream,
            input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens, 
            model, error_message, network_proxy_type,
            attempt_count, load_balancing_path, client_request_headers, client_request_body,
            server_request_headers, server_request_body, server_response_headers, 
            server_response_body, retry_details, debug_mode
        FROM proxy_logs".to_string();

        let mut conditions = Vec::new();
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(f) = &filter {
            if let Some(endpoint_id) = &f.endpoint_id {
                conditions.push("endpoint_id = ?".to_string());
                params_vec.push(Box::new(endpoint_id.clone()));
            }
            
            if let Some(endpoint_name) = &f.endpoint_name {
                conditions.push("endpoint_name LIKE ?".to_string());
                params_vec.push(Box::new(format!("%{}%", endpoint_name)));
            }

            if let Some(success) = f.success_only {
                if success {
                    conditions.push("error_message IS NULL".to_string());
                } else {
                    conditions.push("error_message IS NOT NULL".to_string());
                }
            }

            if let Some(method) = &f.method {
                conditions.push("method = ?".to_string());
                params_vec.push(Box::new(method.clone()));
            }

            if let Some(min_code) = f.status_code_min {
                conditions.push("status_code >= ?".to_string());
                params_vec.push(Box::new(min_code as i64));
            }

            if let Some(max_code) = f.status_code_max {
                conditions.push("status_code <= ?".to_string());
                params_vec.push(Box::new(max_code as i64));
            }

            if let Some(has_errors) = f.has_errors {
                if has_errors {
                    conditions.push("error_message IS NOT NULL".to_string());
                } else {
                    conditions.push("error_message IS NULL".to_string());
                }
            }

            if let Some(min_duration) = f.min_duration {
                conditions.push("duration_ms >= ?".to_string());
                params_vec.push(Box::new(min_duration as i64));
            }

            if let Some(max_duration) = f.max_duration {
                conditions.push("duration_ms <= ?".to_string());
                params_vec.push(Box::new(max_duration as i64));
            }

            if let Some(model) = &f.model {
                conditions.push("model = ?".to_string());
                params_vec.push(Box::new(model.clone()));
            }

            if let Some(exclude_model) = &f.exclude_model {
                conditions.push("(model IS NULL OR model != ?)".to_string());
                params_vec.push(Box::new(exclude_model.clone()));
            }

            if let Some(debug_only) = f.debug_mode_only {
                conditions.push(format!("debug_mode = {}", if debug_only { 1 } else { 0 }));
            }

            if let Some(min_retry) = f.retry_count_min {
                conditions.push("attempt_count >= ?".to_string());
                params_vec.push(Box::new(min_retry as i64));
            }

            if let Some(max_retry) = f.retry_count_max {
                conditions.push("attempt_count <= ?".to_string());
                params_vec.push(Box::new(max_retry as i64));
            }

            // 全文搜索支持
            if let Some(search_text) = &f.search_text {
                if !search_text.trim().is_empty() {
                    // 使用FTS进行搜索
                    query = format!(
                        "SELECT 
                            p.timestamp, p.request_id, p.endpoint_id, p.endpoint_name, p.client_ip, p.method, p.path,
                            p.status_code, p.duration_ms, p.request_size, p.response_size, p.is_stream,
                            p.input_tokens, p.output_tokens, p.model, p.error_message, p.network_proxy_type,
                            p.attempt_count, p.load_balancing_path, p.client_request_headers, p.client_request_body,
                            p.server_request_headers, p.server_request_body, p.server_response_headers, 
                            p.server_response_body, p.retry_details, p.debug_mode
                        FROM proxy_logs p 
                        INNER JOIN proxy_logs_fts fts ON p.id = fts.rowid 
                        WHERE proxy_logs_fts MATCH ?"
                    );
                    params_vec.insert(0, Box::new(search_text.clone()));
                }
            }

            if let Some(time_range) = &f.time_range {
                let cutoff_time = self.parse_time_range(time_range)?;
                conditions.push("timestamp >= ?".to_string());
                params_vec.push(Box::new(cutoff_time.to_rfc3339()));
            }
        }

        // 如果没有使用FTS搜索，添加WHERE条件
        if !query.contains("proxy_logs_fts MATCH") && !conditions.is_empty() {
            query.push_str(" WHERE ");
            query.push_str(&conditions.join(" AND "));
        } else if query.contains("proxy_logs_fts MATCH") && !conditions.is_empty() {
            query.push_str(" AND ");
            query.push_str(&conditions.join(" AND "));
        }

        query.push_str(" ORDER BY timestamp DESC LIMIT ? OFFSET ?");

        let mut stmt = conn.prepare(&query)
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare logs query: {}", e)))?;

        // 构建参数
        let mut final_params: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
        final_params.push(&limit);
        final_params.push(&offset);

        let rows = stmt.query_map(final_params.as_slice(), |row| {
            let timestamp_str: String = row.get(0)?;
            let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|_| rusqlite::Error::InvalidColumnType(0, "timestamp".to_string(), rusqlite::types::Type::Text))?
                .with_timezone(&Utc);

            Ok(ProxyLogEntry {
                timestamp,
                request_id: row.get(1)?,
                endpoint_id: row.get(2)?,
                endpoint_name: row.get(3)?,
                client_ip: row.get(4)?,
                method: row.get(5)?,
                path: row.get(6)?,
                status_code: row.get::<_, i64>(7)? as u16,
                duration_ms: row.get::<_, i64>(8)? as u64,
                request_size: row.get::<_, i64>(9)? as u64,
                response_size: row.get::<_, i64>(10)? as u64,
                is_stream: row.get::<_, i64>(11)? != 0,
                input_tokens: row.get::<_, Option<i64>>(12)?.map(|x| x as u64),
                output_tokens: row.get::<_, Option<i64>>(13)?.map(|x| x as u64),
                cache_creation_input_tokens: row.get::<_, Option<i64>>(14)?.map(|x| x as u64),
                cache_read_input_tokens: row.get::<_, Option<i64>>(15)?.map(|x| x as u64),
                model: row.get(16)?,
                error_message: row.get(17)?,
                network_proxy_type: row.get(18)?,
                attempt_count: row.get::<_, i64>(19)? as u32,
                load_balancing_path: row.get(20)?,
                client_request_headers: row.get(21)?,
                client_request_body: row.get(22)?,
                server_request_headers: row.get(23)?,
                server_request_body: row.get(24)?,
                server_response_headers: row.get(25)?,
                server_response_body: row.get(26)?,
                retry_details: row.get(27)?,
                debug_mode: row.get::<_, i64>(28)? != 0,
            })
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query logs: {}", e)))?;

        let mut logs = Vec::new();
        for row in rows {
            logs.push(row.map_err(|e| ProxyError::DatabaseError(format!("Failed to process log row: {}", e)))?);
        }

        Ok(logs)
    }
    
    pub async fn export_logs(
        &self,
        format: String,
        time_range: String,
        file_path: String,
    ) -> Result<String, ProxyError> {
        let cutoff_time = self.parse_time_range(&time_range)?;
        let logs = self.get_logs(u32::MAX, 0, Some(ProxyLogFilter {
            endpoint_id: None,
            endpoint_name: None,
            success_only: None,
            time_range: Some(time_range.clone()),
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
        })).await?;

        let logs_count = logs.len();
        
        match format.to_lowercase().as_str() {
            "json" => {
                let json_data = serde_json::to_string_pretty(&logs)
                    .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize logs to JSON: {}", e)))?;
                
                std::fs::write(&file_path, json_data)
                    .map_err(|e| ProxyError::DatabaseError(format!("Failed to write JSON file: {}", e)))?;
            }
            "csv" => {
                let mut csv_content = String::from("timestamp,endpoint_id,method,path,status_code,duration_ms,input_tokens,output_tokens,model,success\n");
                
                for log in &logs {
                    csv_content.push_str(&format!(
                        "{},{},{},{},{},{},{},{},{},{}\n",
                        log.timestamp.to_rfc3339(),
                        log.endpoint_id,
                        log.method,
                        log.path,
                        log.status_code,
                        log.duration_ms,
                        log.input_tokens.unwrap_or(0),
                        log.output_tokens.unwrap_or(0),
                        log.model.clone().unwrap_or_else(|| "".to_string()),
                        log.error_message.is_none(),
                    ));
                }
                
                std::fs::write(&file_path, csv_content)
                    .map_err(|e| ProxyError::DatabaseError(format!("Failed to write CSV file: {}", e)))?;
            }
            _ => {
                return Err(ProxyError::InvalidConfiguration(format!("Unsupported export format: {}", format)));
            }
        }

        Ok(format!("Successfully exported {} logs to {}", logs_count, file_path))
    }

    /// 清理旧日志（用于定期维护）
    pub async fn cleanup_old_logs(&self, days_to_keep: u32) -> Result<u64, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let cutoff_time = Utc::now() - Duration::days(days_to_keep as i64);

        let deleted_count = conn.execute(
            "DELETE FROM proxy_logs WHERE timestamp < ?1",
            params![cutoff_time.to_rfc3339()],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to cleanup old logs: {}", e)))?;

        // 执行VACUUM来回收空间
        conn.execute("VACUUM", [])
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to vacuum database: {}", e)))?;

        Ok(deleted_count as u64)
    }

    /// 获取数据库统计信息
    pub async fn get_database_stats(&self) -> Result<DatabaseStats, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let total_logs: i64 = conn.query_row(
            "SELECT COUNT(*) FROM proxy_logs",
            [],
            |row| row.get(0)
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to get log count: {}", e)))?;

        let total_endpoints: i64 = conn.query_row(
            "SELECT COUNT(*) FROM endpoint_stats",
            [],
            |row| row.get(0)
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to get endpoint count: {}", e)))?;

        let oldest_log: Option<String> = conn.query_row(
            "SELECT timestamp FROM proxy_logs ORDER BY timestamp ASC LIMIT 1",
            [],
            |row| row.get(0)
        ).optional().map_err(|e| ProxyError::DatabaseError(format!("Failed to get oldest log: {}", e)))?;

        let newest_log: Option<String> = conn.query_row(
            "SELECT timestamp FROM proxy_logs ORDER BY timestamp DESC LIMIT 1",
            [],
            |row| row.get(0)
        ).optional().map_err(|e| ProxyError::DatabaseError(format!("Failed to get newest log: {}", e)))?;

        Ok(DatabaseStats {
            total_logs: total_logs as u64,
            total_endpoints: total_endpoints as u64,
            oldest_log_timestamp: oldest_log,
            newest_log_timestamp: newest_log,
            database_size_mb: 0.0, // 可以通过文件系统API获取
        })
    }

    /// 保存代理配置到数据库
    pub async fn save_proxy_config(&self, config: &ProxyConfig) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let global_network_proxy_json = config.global_network_proxy
            .as_ref()
            .map(|proxy| serde_json::to_string(proxy))
            .transpose()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize network proxy: {}", e)))?;

        // 更新代理配置
        conn.execute(
            "INSERT OR REPLACE INTO proxy_config (
                id, enabled, host, port, skip_local_auth,
                load_balancing_strategy, retry_attempts,
                logging_enabled, logging_level, max_file_size_mb, retention_days,
                global_network_proxy_config, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, datetime('now'))",
            params![
                1,
                if config.local_proxy.enabled { 1 } else { 0 },
                config.local_proxy.host,
                config.local_proxy.port,
                if config.local_proxy.skip_local_auth { 1 } else { 0 },
                format!("{:?}", config.load_balancing.strategy).to_lowercase(),
                config.load_balancing.retry_attempts,
                if config.logging.enabled { 1 } else { 0 },
                format!("{:?}", config.logging.level).to_lowercase(),
                config.logging.max_file_size_mb,
                config.logging.retention_days,
                global_network_proxy_json,
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to save proxy config: {}", e)))?;

        // 清除旧端点
        conn.execute("DELETE FROM proxy_endpoints", [])
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to clear endpoints: {}", e)))?;

        // 插入新端点
        for endpoint in &config.endpoints {
            let network_proxy_json = endpoint.network_proxy
                .as_ref()
                .map(|proxy| serde_json::to_string(proxy))
                .transpose()
                .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize endpoint network proxy: {}", e)))?;

            let auth_config_json = endpoint.auth_config
                .as_ref()
                .map(|auth| serde_json::to_string(auth))
                .transpose()
                .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize auth config: {}", e)))?;

            conn.execute(
                "INSERT INTO proxy_endpoints (
                    id, name, url, api_key, priority, weight, timeout_ms, enabled,
                    network_proxy_config, auth_config, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, datetime('now'))",
                params![
                    endpoint.id,
                    endpoint.name,
                    endpoint.url,
                    endpoint.api_key,
                    endpoint.priority,
                    endpoint.weight,
                    endpoint.timeout_ms,
                    if endpoint.enabled { 1 } else { 0 },
                    network_proxy_json,
                    auth_config_json,
                ],
            ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert endpoint {}: {}", endpoint.id, e)))?;
        }

        Ok(())
    }

    /// 从数据库加载代理配置
    pub async fn load_proxy_config(&self) -> Result<ProxyConfig, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        // 加载代理配置
        let config_row = conn.query_row(
            "SELECT enabled, host, port, skip_local_auth, load_balancing_strategy, retry_attempts,
                    logging_enabled, logging_level, max_file_size_mb, retention_days,
                    global_network_proxy_config
             FROM proxy_config WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? == 1,
                    row.get::<_, String>(1)?,
                    row.get::<_, u16>(2)?,
                    row.get::<_, i64>(3)? == 1,
                    row.get::<_, String>(4)?,
                    row.get::<_, u32>(5)?,
                    row.get::<_, i64>(6)? == 1,
                    row.get::<_, String>(7)?,
                    row.get::<_, u32>(8)?,
                    row.get::<_, u32>(9)?,
                    row.get::<_, Option<String>>(10)?,
                ))
            }
        ).optional().map_err(|e| ProxyError::DatabaseError(format!("Failed to load proxy config: {}", e)))?;

        let (enabled, host, port, skip_local_auth, lb_strategy, retry_attempts, 
             logging_enabled, logging_level, max_file_size_mb, retention_days, 
             global_network_proxy_json) = config_row.unwrap_or((
            false, "127.0.0.1".to_string(), 3128, false, "priority".to_string(), 2,
            true, "info".to_string(), 10, 7, None
        ));

        // 解析网络代理配置
        let global_network_proxy = if let Some(proxy_json) = global_network_proxy_json {
            Some(serde_json::from_str(&proxy_json)
                .map_err(|e| ProxyError::DatabaseError(format!("Failed to parse network proxy config: {}", e)))?)
        } else {
            None
        };

        // 解析负载均衡策略
        use crate::proxy::types::LoadBalancingStrategy;
        let strategy = match lb_strategy.as_str() {
            "round_robin" => LoadBalancingStrategy::RoundRobin,
            "weighted" => LoadBalancingStrategy::Weighted,
            _ => LoadBalancingStrategy::Priority,
        };

        // 解析日志级别
        use crate::proxy::types::LogLevel;
        let log_level = match logging_level.as_str() {
            "debug" => LogLevel::Debug,
            "warn" => LogLevel::Warn,
            "error" => LogLevel::Error,
            _ => LogLevel::Info,
        };

        // 加载端点
        let mut stmt = conn.prepare(
            "SELECT id, name, url, api_key, priority, weight, timeout_ms, enabled,
                    network_proxy_config, auth_config
             FROM proxy_endpoints ORDER BY priority ASC"
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare endpoints query: {}", e)))?;

        let endpoint_rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, u32>(4)?,
                row.get::<_, u32>(5)?,
                row.get::<_, u64>(6)?,
                row.get::<_, i64>(7)? == 1,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
            ))
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query endpoints: {}", e)))?;

        let mut endpoints = Vec::new();
        for endpoint_result in endpoint_rows {
            let (id, name, url, api_key, priority, weight, timeout_ms, enabled,
                 network_proxy_json, auth_config_json) = endpoint_result
                .map_err(|e| ProxyError::DatabaseError(format!("Failed to process endpoint row: {}", e)))?;

            let network_proxy = if let Some(proxy_json) = network_proxy_json {
                Some(serde_json::from_str(&proxy_json)
                    .map_err(|e| ProxyError::DatabaseError(format!("Failed to parse endpoint network proxy: {}", e)))?)
            } else {
                None
            };

            let auth_config = if let Some(auth_json) = auth_config_json {
                Some(serde_json::from_str(&auth_json)
                    .map_err(|e| ProxyError::DatabaseError(format!("Failed to parse auth config: {}", e)))?)
            } else {
                None
            };

            use crate::proxy::types::ProxyEndpoint;
            endpoints.push(ProxyEndpoint {
                id,
                name,
                url,
                api_key,
                priority,
                weight,
                timeout_ms,
                enabled,
                network_proxy,
                auth_config,
            });
        }

        // 构建配置对象
        Ok(ProxyConfig {
            local_proxy: LocalProxyConfig {
                enabled,
                host,
                port,
                skip_local_auth,
            },
            endpoints,
            load_balancing: LoadBalancingConfig {
                strategy,
                retry_attempts,
            },
            logging: LoggingConfig {
                enabled: logging_enabled,
                level: log_level,
                max_file_size_mb,
                retention_days,
            },
            global_network_proxy,
        })
    }

    /// 添加单个端点
    pub async fn add_endpoint(&self, endpoint: &ProxyEndpoint) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let network_proxy_json = endpoint.network_proxy
            .as_ref()
            .map(|proxy| serde_json::to_string(proxy))
            .transpose()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize network proxy: {}", e)))?;

        let auth_config_json = endpoint.auth_config
            .as_ref()
            .map(|auth| serde_json::to_string(auth))
            .transpose()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize auth config: {}", e)))?;

        conn.execute(
            "INSERT INTO proxy_endpoints (
                id, name, url, api_key, priority, weight, timeout_ms, enabled,
                network_proxy_config, auth_config
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                endpoint.id,
                endpoint.name,
                endpoint.url,
                endpoint.api_key,
                endpoint.priority,
                endpoint.weight,
                endpoint.timeout_ms,
                if endpoint.enabled { 1 } else { 0 },
                network_proxy_json,
                auth_config_json,
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert endpoint: {}", e)))?;

        Ok(())
    }

    /// 更新端点
    pub async fn update_endpoint(&self, endpoint: &ProxyEndpoint) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let network_proxy_json = endpoint.network_proxy
            .as_ref()
            .map(|proxy| serde_json::to_string(proxy))
            .transpose()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize network proxy: {}", e)))?;

        let auth_config_json = endpoint.auth_config
            .as_ref()
            .map(|auth| serde_json::to_string(auth))
            .transpose()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to serialize auth config: {}", e)))?;

        let updated_rows = conn.execute(
            "UPDATE proxy_endpoints SET
                name = ?2, url = ?3, api_key = ?4, priority = ?5, weight = ?6,
                timeout_ms = ?7, enabled = ?8, network_proxy_config = ?9,
                auth_config = ?10, updated_at = datetime('now')
             WHERE id = ?1",
            params![
                endpoint.id,
                endpoint.name,
                endpoint.url,
                endpoint.api_key,
                endpoint.priority,
                endpoint.weight,
                endpoint.timeout_ms,
                if endpoint.enabled { 1 } else { 0 },
                network_proxy_json,
                auth_config_json,
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to update endpoint: {}", e)))?;

        if updated_rows == 0 {
            return Err(ProxyError::DatabaseError(format!("Endpoint with ID '{}' not found", endpoint.id)));
        }

        Ok(())
    }

    /// 删除端点
    pub async fn remove_endpoint(&self, endpoint_id: &str) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let deleted_rows = conn.execute(
            "DELETE FROM proxy_endpoints WHERE id = ?1",
            params![endpoint_id],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to delete endpoint: {}", e)))?;

        if deleted_rows == 0 {
            return Err(ProxyError::DatabaseError(format!("Endpoint with ID '{}' not found", endpoint_id)));
        }

        Ok(())
    }

    /// 获取数据库中记录的所有可用模型
    pub async fn get_available_models(&self) -> Result<Vec<String>, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let mut stmt = conn.prepare("SELECT DISTINCT model FROM proxy_logs WHERE model IS NOT NULL AND model != '' ORDER BY model")
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare statement: {}", e)))?;

        let model_rows = stmt.query_map([], |row| {
            Ok(row.get::<_, String>(0)?)
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query models: {}", e)))?;

        let mut models = Vec::new();
        for model in model_rows {
            models.push(model.map_err(|e| ProxyError::DatabaseError(format!("Failed to process model: {}", e)))?);
        }

        Ok(models)
    }

    /// 创建预日志条目（请求开始时立即记录）
    pub fn create_pre_log(&self, pre_log: &PreLogEntry) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let status_str = match &pre_log.status {
            RequestStatus::Received => "received".to_string(),
            RequestStatus::Connecting { endpoint_name, attempt } => {
                format!("connecting:{}:{}", endpoint_name, attempt)
            },
            RequestStatus::WaitingResponse { endpoint_name, attempt } => {
                format!("waiting:{}:{}", endpoint_name, attempt)
            },
            RequestStatus::Streaming { endpoint_name, bytes_sent, estimated_total } => {
                format!("streaming:{}:{}:{}", endpoint_name, bytes_sent, estimated_total.unwrap_or(0))
            },
            RequestStatus::StreamingCompleted { endpoint_name, total_bytes, duration_ms } => {
                format!("streaming_completed:{}:{}:{}", endpoint_name, total_bytes, duration_ms)
            },
            RequestStatus::Completed => "completed".to_string(),
            RequestStatus::Failed { error } => format!("failed:{}", error),
        };

        let status_updates_json = serde_json::to_string(&pre_log.status_updates)
            .unwrap_or_else(|_| "[]".to_string());

        conn.execute(
            "INSERT INTO pre_logs (
                request_id, timestamp, client_ip, method, path, is_stream,
                client_request_headers, client_request_body, model, status, 
                status_details, debug_mode, status_updates, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, datetime('now'))",
            params![
                pre_log.request_id,
                pre_log.timestamp.to_rfc3339(),
                pre_log.client_ip,
                pre_log.method,
                pre_log.path,
                if pre_log.is_stream { 1 } else { 0 },
                pre_log.client_request_headers,
                pre_log.client_request_body,
                pre_log.model,
                &status_str, // 确保使用引用
                "", // status_details 初始为空
                if pre_log.debug_mode { 1 } else { 0 },
                status_updates_json,
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to insert pre-log entry: {}", e)))?;

        eprintln!("📝 Created pre-log entry for request {} with status: {}", pre_log.request_id, status_str);
        Ok(())
    }

    /// 更新预日志状态
    pub fn update_pre_log_status(&self, request_id: &str, status: &RequestStatus, details: Option<&str>) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let status_str = match status {
            RequestStatus::Received => "received".to_string(),
            RequestStatus::Connecting { endpoint_name, attempt } => {
                format!("connecting:{}:{}", endpoint_name, attempt)
            },
            RequestStatus::WaitingResponse { endpoint_name, attempt } => {
                format!("waiting:{}:{}", endpoint_name, attempt)
            },
            RequestStatus::Streaming { endpoint_name, bytes_sent, estimated_total } => {
                format!("streaming:{}:{}:{}", endpoint_name, bytes_sent, estimated_total.unwrap_or(0))
            },
            RequestStatus::StreamingCompleted { endpoint_name, total_bytes, duration_ms } => {
                format!("streaming_completed:{}:{}:{}", endpoint_name, total_bytes, duration_ms)
            },
            RequestStatus::Completed => "completed".to_string(),
            RequestStatus::Failed { error } => format!("failed:{}", error),
        };

        // 获取当前的状态更新历史
        let mut status_updates: Vec<RequestStatusUpdate> = conn.query_row(
            "SELECT status_updates FROM pre_logs WHERE request_id = ?1",
            params![request_id],
            |row| {
                let updates_json: String = row.get(0)?;
                Ok(serde_json::from_str(&updates_json).unwrap_or_else(|_| Vec::new()))
            }
        ).unwrap_or_else(|_| Vec::new());

        // 添加新的状态更新
        status_updates.push(RequestStatusUpdate {
            timestamp: Utc::now(),
            status: status.clone(),
            details: details.map(|s| s.to_string()),
        });

        let status_updates_json = serde_json::to_string(&status_updates)
            .unwrap_or_else(|_| "[]".to_string());

        conn.execute(
            "UPDATE pre_logs SET status = ?1, status_details = ?2, status_updates = ?3, updated_at = datetime('now') 
             WHERE request_id = ?4",
            params![
                &status_str, // 确保使用引用
                details.unwrap_or(""),
                status_updates_json,
                request_id,
            ],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to update pre-log status: {}", e)))?;

        eprintln!("🔄 Updated pre-log status for request {} to: {} (details: {})", 
                  request_id, status_str, details.unwrap_or("N/A"));

        match status {
            RequestStatus::Connecting { endpoint_name, attempt } => {
                eprintln!("🔄 Updated pre-log: {} -> Connecting to {} (attempt {})", request_id, endpoint_name, attempt);
            },
            RequestStatus::WaitingResponse { endpoint_name, attempt } => {
                eprintln!("⏳ Updated pre-log: {} -> Waiting for {} response (attempt {})", request_id, endpoint_name, attempt);
            },
            RequestStatus::Streaming { endpoint_name, bytes_sent, estimated_total } => {
                let progress = if let Some(total) = estimated_total {
                    format!("({:.1}%)", (*bytes_sent as f64 / *total as f64) * 100.0)
                } else {
                    format!("({} bytes)", bytes_sent)
                };
                eprintln!("📡 Updated pre-log: {} -> Streaming from {} {}", request_id, endpoint_name, progress);
            },
            RequestStatus::StreamingCompleted { endpoint_name, total_bytes, duration_ms } => {
                eprintln!("🔄 Updated pre-log: {} -> Streaming completed from {} ({} bytes, {}ms)", 
                          request_id, endpoint_name, total_bytes, duration_ms);
            },
            RequestStatus::Completed => {
                eprintln!("✅ Updated pre-log: {} -> Completed", request_id);
            },
            RequestStatus::Failed { error } => {
                eprintln!("❌ Updated pre-log: {} -> Failed: {}", request_id, error);
            },
            _ => {}
        }

        Ok(())
    }

    /// 从状态字符串解析RequestStatus
    pub fn parse_request_status(status_str: &str) -> Result<RequestStatus, ProxyError> {
        let parts: Vec<&str> = status_str.split(':').collect();
        match parts.first().map(|s| *s) {
            Some("received") => Ok(RequestStatus::Received),
            Some("connecting") if parts.len() >= 3 => {
                Ok(RequestStatus::Connecting {
                    endpoint_name: parts.get(1).unwrap_or(&"unknown").to_string(),
                    attempt: parts.get(2).unwrap_or(&"1").parse().unwrap_or(1),
                })
            },
            Some("waiting") if parts.len() >= 3 => {
                Ok(RequestStatus::WaitingResponse {
                    endpoint_name: parts.get(1).unwrap_or(&"unknown").to_string(),
                    attempt: parts.get(2).unwrap_or(&"1").parse().unwrap_or(1),
                })
            },
            Some("streaming") if parts.len() >= 4 => {
                let bytes_sent = parts.get(2).unwrap_or(&"0").parse().unwrap_or(0);
                let estimated_total = parts.get(3).unwrap_or(&"0").parse::<u64>().ok()
                    .filter(|&x| x > 0);
                Ok(RequestStatus::Streaming {
                    endpoint_name: parts.get(1).unwrap_or(&"unknown").to_string(),
                    bytes_sent,
                    estimated_total,
                })
            },
            Some("streaming_completed") if parts.len() >= 4 => {
                Ok(RequestStatus::StreamingCompleted {
                    endpoint_name: parts.get(1).unwrap_or(&"unknown").to_string(),
                    total_bytes: parts.get(2).unwrap_or(&"0").parse().unwrap_or(0),
                    duration_ms: parts.get(3).unwrap_or(&"0").parse().unwrap_or(0),
                })
            },
            Some("completed") => Ok(RequestStatus::Completed),
            Some("failed") => {
                let error = if parts.len() > 1 {
                    parts[1..].join(":")
                } else {
                    "Unknown error".to_string()
                };
                Ok(RequestStatus::Failed { error })
            },
            _ => Err(ProxyError::DatabaseError(format!("Invalid status string: {}", status_str))),
        }
    }

    /// 删除已完成的预日志（通常在创建最终日志后调用）
    pub fn cleanup_pre_log(&self, request_id: &str) -> Result<(), ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        conn.execute(
            "DELETE FROM pre_logs WHERE request_id = ?1",
            params![request_id],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to delete pre-log entry: {}", e)))?;

        eprintln!("🧹 Cleaned up pre-log for request {}", request_id);
        Ok(())
    }

    /// 获取所有预日志条目
    pub fn get_pre_logs(&self) -> Result<Vec<PreLogEntry>, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let mut stmt = conn.prepare("
            SELECT request_id, timestamp, client_ip, method, path, is_stream, 
                   client_request_headers, client_request_body, model, status, 
                   status_updates, debug_mode 
            FROM pre_logs 
            ORDER BY timestamp DESC
        ").map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare pre-logs query: {}", e)))?;

        let pre_log_iter = stmt.query_map([], |row| {
            let request_id: String = row.get(0)?;
            let timestamp_str: String = row.get(1)?;
            let client_ip: String = row.get(2)?;
            let method: String = row.get(3)?;
            let path: String = row.get(4)?;
            let is_stream: bool = row.get(5)?;
            let client_request_headers: Option<String> = row.get(6)?;
            let client_request_body: Option<String> = row.get(7)?;
            let model: Option<String> = row.get(8)?;
            let status_str: String = row.get(9)?;
            let status_updates_str: Option<String> = row.get(10)?;
            let debug_mode: bool = row.get(11)?;

            // 解析时间戳
            let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|_| rusqlite::Error::InvalidColumnType(0, "timestamp".to_string(), rusqlite::types::Type::Text))?
                .with_timezone(&Utc);

            // 使用全局解析函数解析状态
            let status = parse_request_status(&status_str);

            // 解析状态更新历史
            let status_updates = if let Some(updates_str) = status_updates_str {
                serde_json::from_str::<Vec<RequestStatusUpdate>>(&updates_str)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            Ok(PreLogEntry {
                request_id,
                timestamp,
                client_ip,
                method,
                path,
                is_stream,
                client_request_headers,
                client_request_body,
                model,
                status,
                status_updates,
                debug_mode,
            })
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query pre-logs: {}", e)))?;

        let mut pre_logs = Vec::new();
        for pre_log in pre_log_iter {
            pre_logs.push(pre_log.map_err(|e| ProxyError::DatabaseError(format!("Failed to parse pre-log: {}", e)))?);
        }
        Ok(pre_logs)
    }

    /// 根据请求ID获取预日志条目
    pub fn get_pre_log_by_id(&self, request_id: &str) -> Result<Option<PreLogEntry>, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let mut stmt = conn.prepare("
            SELECT request_id, timestamp, client_ip, method, path, is_stream, 
                   client_request_headers, client_request_body, model, status, 
                   status_updates, debug_mode 
            FROM pre_logs 
            WHERE request_id = ?1
        ").map_err(|e| ProxyError::DatabaseError(format!("Failed to prepare pre-log query: {}", e)))?;

        let mut pre_log_iter = stmt.query_map([request_id], |row| {
            let request_id: String = row.get(0)?;
            let timestamp_str: String = row.get(1)?;
            let client_ip: String = row.get(2)?;
            let method: String = row.get(3)?;
            let path: String = row.get(4)?;
            let is_stream: bool = row.get(5)?;
            let client_request_headers: Option<String> = row.get(6)?;
            let client_request_body: Option<String> = row.get(7)?;
            let model: Option<String> = row.get(8)?;
            let status_str: String = row.get(9)?;
            let status_updates_str: Option<String> = row.get(10)?;
            let debug_mode: bool = row.get(11)?;

            // 解析时间戳
            let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|_| rusqlite::Error::InvalidColumnType(0, "timestamp".to_string(), rusqlite::types::Type::Text))?
                .with_timezone(&Utc);

            // 使用全局解析函数解析状态
            let status = parse_request_status(&status_str);

            // 解析状态更新历史
            let status_updates = if let Some(updates_str) = status_updates_str {
                serde_json::from_str::<Vec<RequestStatusUpdate>>(&updates_str)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            Ok(PreLogEntry {
                request_id,
                timestamp,
                client_ip,
                method,
                path,
                is_stream,
                client_request_headers,
                client_request_body,
                model,
                status,
                status_updates,
                debug_mode,
            })
        }).map_err(|e| ProxyError::DatabaseError(format!("Failed to query pre-log: {}", e)))?;

        match pre_log_iter.next() {
            Some(pre_log) => Ok(Some(pre_log.map_err(|e| ProxyError::DatabaseError(format!("Failed to parse pre-log: {}", e)))?)),
            None => Ok(None),
        }
    }

    /// 清理指定时间之前的预日志条目
    pub fn cleanup_old_pre_logs(&self, hours_ago: u32) -> Result<u64, ProxyError> {
        let conn = self.connection.lock()
            .map_err(|e| ProxyError::DatabaseError(format!("Failed to lock connection: {}", e)))?;

        let cutoff_time = Utc::now() - chrono::Duration::hours(hours_ago as i64);
        let cutoff_str = cutoff_time.to_rfc3339();

        let affected_rows = conn.execute(
            "DELETE FROM pre_logs WHERE timestamp < ?1",
            params![cutoff_str],
        ).map_err(|e| ProxyError::DatabaseError(format!("Failed to cleanup old pre-logs: {}", e)))?;

        eprintln!("🧹 Cleaned up {} old pre-log entries (older than {} hours)", affected_rows, hours_ago);
        Ok(affected_rows as u64)
    }
}

/// 解析请求状态字符串
fn parse_request_status(status_str: &str) -> RequestStatus {
    if status_str == "received" {
        RequestStatus::Received
    } else if status_str == "completed" {
        RequestStatus::Completed
    } else if status_str.starts_with("connecting:") {
        let parts: Vec<&str> = status_str.splitn(3, ':').collect();
        if parts.len() >= 3 {
            let endpoint_name = parts[1].to_string();
            let attempt = parts[2].parse().unwrap_or(1);
            RequestStatus::Connecting { endpoint_name, attempt }
        } else {
            RequestStatus::Received
        }
    } else if status_str.starts_with("waiting:") {
        let parts: Vec<&str> = status_str.splitn(3, ':').collect();
        if parts.len() >= 3 {
            let endpoint_name = parts[1].to_string();
            let attempt = parts[2].parse().unwrap_or(1);
            RequestStatus::WaitingResponse { endpoint_name, attempt }
        } else {
            RequestStatus::Received
        }
    } else if status_str.starts_with("streaming:") {
        let parts: Vec<&str> = status_str.splitn(4, ':').collect();
        if parts.len() >= 4 {
            let endpoint_name = parts[1].to_string();
            let bytes_sent = parts[2].parse().unwrap_or(0);
            let estimated_total = if parts[3] == "0" { None } else { Some(parts[3].parse().unwrap_or(0)) };
            RequestStatus::Streaming { endpoint_name, bytes_sent, estimated_total }
        } else {
            RequestStatus::Received
        }
    } else if status_str.starts_with("streaming_completed:") {
        let parts: Vec<&str> = status_str.splitn(4, ':').collect();
        if parts.len() >= 4 {
            let endpoint_name = parts[1].to_string();
            let total_bytes = parts[2].parse().unwrap_or(0);
            let duration_ms = parts[3].parse().unwrap_or(0);
            RequestStatus::StreamingCompleted { endpoint_name, total_bytes, duration_ms }
        } else {
            RequestStatus::Received
        }
    } else if status_str.starts_with("failed:") {
        let error = status_str.strip_prefix("failed:").unwrap_or("Unknown error").to_string();
        RequestStatus::Failed { error }
    } else {
        RequestStatus::Received
    }
}