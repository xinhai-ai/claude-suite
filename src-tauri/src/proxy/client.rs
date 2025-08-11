// proxy/client.rs - HTTP客户端（支持网络代理）

use crate::proxy::types::*;
use reqwest::{Client, ClientBuilder, Proxy};
use std::time::Duration;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use url::Url;

/// 支持网络代理的HTTP客户端
#[derive(Debug, Clone)]
pub struct ProxyHttpClient {
    /// 默认客户端（无代理）
    default_client: Client,
    /// 代理客户端映射 (proxy_url -> client)
    proxy_clients: Arc<RwLock<HashMap<String, Client>>>,
}

impl ProxyHttpClient {
    pub fn new() -> Result<Self, ProxyError> {
        // reqwest默认启用gzip、deflate、brotli等编码支持
        // 我们只需要确保不禁用它们即可
        let default_client = ClientBuilder::new()
            .timeout(Duration::from_secs(30))
            .user_agent("Claude-Suite-Proxy/1.0")
            // 不调用no_gzip()、no_deflate()、no_brotli()以保持默认的编码支持
            .build()
            .map_err(|e| ProxyError::NetworkError(format!("Failed to create default client: {}", e)))?;

        Ok(Self {
            default_client,
            proxy_clients: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// 创建或获取代理客户端
    pub async fn get_proxy_client(&self, proxy_config: Option<&NetworkProxyConfig>) -> Result<Client, ProxyError> {
        match proxy_config {
            None => Ok(self.default_client.clone()),
            Some(config) => {
                let proxy_url = format!("{}://{}:{}", 
                    if config.use_tls { "https" } else { "http" }, 
                    config.host, 
                    config.port
                );

                // 检查是否已经创建了该代理客户端
                {
                    let clients = self.proxy_clients.read().await;
                    if let Some(client) = clients.get(&proxy_url) {
                        return Ok(client.clone());
                    }
                }

                // 创建新的代理客户端
                let proxy_client = self.create_proxy_client(config).await?;

                // 缓存代理客户端
                {
                    let mut clients = self.proxy_clients.write().await;
                    clients.insert(proxy_url, proxy_client.clone());
                }

                Ok(proxy_client)
            }
        }
    }

    /// 创建代理客户端
    async fn create_proxy_client(&self, config: &NetworkProxyConfig) -> Result<Client, ProxyError> {
        let proxy_url = format!("{}://{}:{}", 
            match config.proxy_type {
                NetworkProxyType::Http => "http",
                NetworkProxyType::Https => "https", 
                NetworkProxyType::Socks5 => "socks5",
            },
            config.host, 
            config.port
        );

        let mut proxy = Proxy::all(&proxy_url)
            .map_err(|e| ProxyError::NetworkError(format!("Invalid proxy URL {}: {}", proxy_url, e)))?;

        // 添加认证信息
        if let (Some(username), Some(password)) = (&config.username, &config.password) {
            proxy = proxy.basic_auth(username, password);
        }

        // reqwest默认启用所有编码支持，我们只需要确保不禁用它们
        let mut client_builder = ClientBuilder::new()
            .timeout(Duration::from_secs(30))
            .user_agent("Claude-Suite-Proxy/1.0")
            // 不调用no_gzip()、no_deflate()、no_brotli()以保持默认的编码支持
            .proxy(proxy);

        // 如果是HTTPS代理但不使用TLS，则禁用证书验证
        if !config.use_tls {
            client_builder = client_builder.danger_accept_invalid_certs(true);
        }

        client_builder
            .build()
            .map_err(|e| ProxyError::NetworkError(format!("Failed to create proxy client: {}", e)))
    }

    /// 发送HTTP请求
    pub async fn send_request(
        &self,
        method: reqwest::Method,
        url: &str,
        headers: Option<reqwest::header::HeaderMap>,
        body: Option<Vec<u8>>,
        proxy_config: Option<&NetworkProxyConfig>,
        timeout_ms: Option<u64>,
    ) -> Result<reqwest::Response, ProxyError> {
        let client = self.get_proxy_client(proxy_config).await?;
        
        let mut request = client.request(method, url);

        // 设置请求超时
        if let Some(timeout) = timeout_ms {
            request = request.timeout(Duration::from_millis(timeout));
        }

        // 添加请求头
        if let Some(header_map) = headers {
            request = request.headers(header_map);
        }

        // 添加请求体
        if let Some(body_data) = body {
            request = request.body(body_data);
        }

        // 发送请求
        request
            .send()
            .await
            .map_err(|e| ProxyError::NetworkError(format!("Request failed: {}", e)))
    }

    /// 测试网络代理连接
    pub async fn test_proxy_connection(&self, config: &NetworkProxyConfig) -> Result<String, ProxyError> {
        let test_url = "https://api.claude.ai/health"; // 使用一个简单的健康检查端点
        
        match self.send_request(
            reqwest::Method::GET,
            test_url,
            None,
            None,
            Some(config),
            None, // 使用默认超时
        ).await {
            Ok(response) => {
                if response.status().is_success() {
                    Ok(format!("Proxy connection successful - Status: {}", response.status()))
                } else {
                    Ok(format!("Proxy connection established but got HTTP {} from test endpoint", response.status()))
                }
            }
            Err(e) => Err(ProxyError::NetworkError(format!("Proxy test failed: {}", e))),
        }
    }
}

/// 测试端点连接
pub async fn test_endpoint_connection(
    endpoint: ProxyEndpoint,
    proxy_config: Option<NetworkProxyConfig>,
) -> Result<(String, u64), ProxyError> {
    let client = ProxyHttpClient::new()?;
    
    // 验证URL格式
    if !endpoint.url.starts_with("https://") && !endpoint.url.starts_with("http://") {
        return Err(ProxyError::Endpoint(format!("Invalid URL for endpoint '{}': {}", endpoint.name, endpoint.url)));
    }

    // 解析URL
    let url = Url::parse(&endpoint.url)
        .map_err(|e| ProxyError::Endpoint(format!("Cannot parse URL '{}': {}", endpoint.url, e)))?;

    // 构造健康检查URL（尝试访问根路径或健康检查端点）
    let test_urls = vec![
        format!("{}://{}/health", url.scheme(), url.host_str().unwrap_or("")),
        format!("{}://{}/v1/models", url.scheme(), url.host_str().unwrap_or("")), // Claude API models endpoint
        endpoint.url.clone(), // 使用原始URL
    ];

    let mut last_error = None;

    for test_url in test_urls {
        let start_time = std::time::Instant::now();
        
        match client.send_request(
            reqwest::Method::GET,
            &test_url,
            Some(create_default_headers(&endpoint)),
            None,
            proxy_config.as_ref(),
            Some(endpoint.timeout_ms),
        ).await {
            Ok(response) => {
                let response_time_ms = start_time.elapsed().as_millis() as u64;
                let status = response.status();
                
                if status.is_success() || status == reqwest::StatusCode::NOT_FOUND {
                    // 404 is acceptable for health checks, means the server is reachable
                    return Ok((format!("Endpoint '{}' is reachable - Status: {} ({})", 
                        endpoint.name, status.as_u16(), status.canonical_reason().unwrap_or("Unknown")), 
                        response_time_ms));
                } else if status == reqwest::StatusCode::UNAUTHORIZED {
                    // 401 is also acceptable, means auth is required but server is reachable
                    return Ok((format!("Endpoint '{}' is reachable but requires authentication - Status: {}", 
                        endpoint.name, status.as_u16()), 
                        response_time_ms));
                } else {
                    last_error = Some(format!("HTTP {} from {}", status.as_u16(), test_url));
                }
            }
            Err(e) => {
                last_error = Some(format!("Failed to connect to {}: {}", test_url, e));
            }
        }
    }

    Err(ProxyError::Endpoint(format!(
        "Endpoint '{}' is not reachable. Last error: {}", 
        endpoint.name, 
        last_error.unwrap_or_else(|| "Unknown error".to_string())
    )))
}

/// 创建默认的HTTP请求头
fn create_default_headers(endpoint: &ProxyEndpoint) -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    
    // 添加API密钥（如果有）
    if !endpoint.api_key.is_empty() {
        if let Ok(header_value) = reqwest::header::HeaderValue::from_str(&format!("Bearer {}", endpoint.api_key)) {
            headers.insert(reqwest::header::AUTHORIZATION, header_value);
        }
    }

    // 添加默认Content-Type
    headers.insert(
        reqwest::header::CONTENT_TYPE, 
        reqwest::header::HeaderValue::from_static("application/json")
    );

    // 添加User-Agent
    headers.insert(
        reqwest::header::USER_AGENT,
        reqwest::header::HeaderValue::from_static("Claude-Suite-Proxy/1.0")
    );

    headers
}

/// 批量测试多个端点
pub async fn test_multiple_endpoints(
    endpoints: Vec<ProxyEndpoint>,
    proxy_config: Option<NetworkProxyConfig>,
) -> Vec<EndpointTestResult> {
    let mut results = Vec::new();
    
    for endpoint in endpoints {
        let result = match test_endpoint_connection(endpoint.clone(), proxy_config.clone()).await {
            Ok((message, response_time_ms)) => EndpointTestResult {
                endpoint_id: endpoint.id,
                endpoint_name: endpoint.name,
                success: true,
                message,
                response_time_ms,
            },
            Err(e) => EndpointTestResult {
                endpoint_id: endpoint.id,
                endpoint_name: endpoint.name,
                success: false,
                message: format!("Error: {}", e),
                response_time_ms: 0,
            },
        };
        results.push(result);
    }
    
    results
}

/// 端点测试结果
#[derive(Debug, Clone, serde::Serialize)]
pub struct EndpointTestResult {
    pub endpoint_id: String,
    pub endpoint_name: String,
    pub success: bool,
    pub message: String,
    pub response_time_ms: u64,
}