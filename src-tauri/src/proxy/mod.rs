// Cursor API 代理服务器
// 拦截并替换 token

pub mod windows_proxy;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{error, info, warn};
use hyper::Method;

/// 代理服务器配置
pub struct ProxyServer {
    /// 当前使用的 token
    token: Arc<RwLock<Option<String>>>,
    /// 代理监听端口
    port: u16,
}

impl ProxyServer {
    /// 创建新的代理服务器
    pub fn new(port: u16) -> Self {
        Self {
            token: Arc::new(RwLock::new(None)),
            port,
        }
    }

    /// 更新 token
    pub async fn update_token(&self, token: String) {
        let mut t = self.token.write().await;
        *t = Some(token);
        info!("代理服务器 token 已更新");
    }

    /// 获取当前 token
    pub async fn get_token(&self) -> Option<String> {
        let t = self.token.read().await;
        t.clone()
    }

    /// 启动代理服务器
    pub async fn start(self: Arc<Self>) -> Result<(), String> {
        use hyper::service::{make_service_fn, service_fn};
        use hyper::Server;
        use hyper::header::{ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue};

        let addr = SocketAddr::from(([0, 0, 0, 0], self.port)); // 监听所有接口
        let token = self.token.clone();

        let make_svc = make_service_fn(move |_| {
            let token = token.clone();
            async move {
                Ok::<_, Infallible>(service_fn(move |req| {
                    Self::handle_request(req, token.clone())
                }))
            }
        });

        info!("代理服务器启动中，监听地址: {}", addr);

        match Server::try_bind(&addr) {
            Ok(builder) => {
                let server = builder.serve(make_svc);
                info!("✅ 代理服务器已启动: http://{}", addr);
                
                if let Err(e) = server.await {
                    error!("代理服务器运行错误: {}", e);
                    return Err(format!("代理服务器错误: {}", e));
                }
                Ok(())
            }
            Err(e) => {
                error!("代理服务器绑定失败: {}", e);
                Err(format!("代理服务器绑定失败: {}", e))
            }
        }
    }

    /// 处理请求
    async fn handle_request(
        mut req: hyper::Request<hyper::Body>,
        token: Arc<RwLock<Option<String>>>,
    ) -> Result<hyper::Response<hyper::Body>, Infallible> {
        use hyper::header::{HeaderValue, AUTHORIZATION, ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_HEADERS};
        use hyper::{Body, Client, Response, StatusCode};

        let uri = req.uri().clone();
        let method = req.method().clone();
        let host = uri.host().unwrap_or("unknown");

        info!("📨 代理请求: {} {} (Host: {})", method, uri.path(), host);

        // 处理CORS预检请求
        if method == Method::OPTIONS {
            info!("处理OPTIONS预请求");
            let response = Response::builder()
                .status(StatusCode::OK)
                .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .header(ACCESS_CONTROL_ALLOW_METHODS, "*")
                .header(ACCESS_CONTROL_ALLOW_HEADERS, "*")
                .body(Body::empty())
                .unwrap();
            return Ok(response);
        }

        // 如果是 Cursor API 请求，替换 token
        if host.contains("cursor.sh") || host.contains("cursor.com") {
            let token_guard = token.read().await;
            if let Some(ref token_value) = *token_guard {
                // 替换 Authorization header
                let bearer_token = format!("Bearer {}", token_value);
                match HeaderValue::from_str(&bearer_token) {
                    Ok(header_value) => {
                        req.headers_mut().insert(AUTHORIZATION, header_value);
                        info!("✅ Token 已替换");
                    }
                    Err(e) => {
                        warn!("⚠️  Token header 创建失败: {}", e);
                    }
                }
            } else {
                warn!("⚠️  代理服务器没有可用的 token");
            }
        }
        
        // 如果是 jbemail.asia 请求，直接转发
        if host.contains("jbemail.asia") || uri.path().starts_with("/api") {
            info!("📨 转发 jbemail.asia 请求: {} {}", method, uri.path());
        }

        // 转发请求
        match Self::forward_request(req).await {
            Ok(mut response) => {
                info!("✅ 请求转发成功，状态码: {}", response.status());
                
                // 如果是重定向，记录Location头
                if response.status().is_redirection() {
                    if let Some(location) = response.headers().get("location") {
                        if let Ok(location_str) = location.to_str() {
                            info!("🔄 返回重定向响应 Location: {}", location_str);
                        }
                    }
                }
                
                // 添加CORS头
                response.headers_mut().insert(
                    ACCESS_CONTROL_ALLOW_ORIGIN, 
                    HeaderValue::from_static("*")
                );
                response.headers_mut().insert(
                    ACCESS_CONTROL_ALLOW_METHODS, 
                    HeaderValue::from_static("*")
                );
                response.headers_mut().insert(
                    ACCESS_CONTROL_ALLOW_HEADERS, 
                    HeaderValue::from_static("*")
                );
                
                Ok(response)
            }
            Err(e) => {
                error!("❌ 转发请求失败: {}", e);
                Ok(Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(Body::from(format!("代理错误: {}", e)))
                    .unwrap())
            }
        }
    }

    /// 转发请求到目标服务器
    async fn forward_request(
        req: hyper::Request<hyper::Body>,
    ) -> Result<hyper::Response<hyper::Body>, Box<dyn std::error::Error>> {
        use hyper::{Client, Uri};
        use hyper::client::HttpConnector;
        use hyper_tls::HttpsConnector;
        use std::time::Duration;

        // 创建支持 HTTPS 的客户端
        let https = HttpsConnector::new();
        let https_client = Client::builder().build::<_, hyper::Body>(https);
        
        // 创建纯HTTP客户端用于jbemail.asia
        let http_client = Client::builder().build::<_, hyper::Body>(hyper::client::HttpConnector::new());

        // 重建 URI（需要完整的 URL）
        let uri = req.uri().clone();
        
        // 在into_parts之前保存需要的headers（只保存Node.js代理中使用的头）
        let user_agent = req.headers().get("user-agent").cloned();
        let accept = req.headers().get("accept").cloned();
        let referer = req.headers().get("referer").cloned();
        
        let target_uri = if uri.scheme().is_none() {
            // 如果没有 scheme，根据请求确定目标
            let host = uri.authority()
                .map(|a| a.as_str())
                .unwrap_or("unknown");
            
            let path = uri.path_and_query()
                .map(|p| p.as_str())
                .unwrap_or("/");
            
            // 如果是/api路径，转发到jbemail.asia (使用HTTP避免重定向)
            if path.starts_with("/api") {
                // 直接使用完整的路径和查询参数，不要重复添加
                format!("http://jbemail.asia{}", path).parse::<Uri>()?
            } else if host.contains("jbemail.asia") {
                // 强制使用HTTP访问jbemail.asia
                format!("http://{}{}", host, path).parse::<Uri>()?
            } else if host.contains("bsmail.xyz") {
                // 如果是bsmail.xyz，使用HTTPS
                format!("https://{}{}", host, path).parse::<Uri>()?
            } else {
                format!("https://{}{}", host, path).parse::<Uri>()?
            }
        } else {
            uri
        };

        let (mut parts, body) = req.into_parts();
        let target_host = target_uri.host().unwrap_or_default().to_string();
        parts.uri = target_uri.clone();

        // 清空原有头，只添加Node.js代理中的关键头信息
        parts.headers.clear();
        
        // 转发关键头信息（完全按照Node.js代理）
        if let Some(user_agent) = user_agent {
            parts.headers.insert("user-agent", user_agent);
        }
        if let Some(accept) = accept {
            parts.headers.insert("accept", accept);
        }
        
        // 添加Referer头（按照Node.js代理的逻辑：如果没有referer，使用默认值）
        if target_host.contains("jbemail.asia") {
            if let Some(referer) = referer {
                parts.headers.insert("referer", referer);
            } else {
                parts.headers.insert("referer", "http://jbemail.asia/".parse().unwrap());
            }
            info!("🔧 设置HTTP访问jbemail.asia: {}", target_uri);
        }

        let new_req = hyper::Request::from_parts(parts, body);
        
        // 打印详细的请求信息用于调试
        info!("🔍 发送请求详情:");
        info!("  URL: {}", new_req.uri());
        info!("  Method: {}", new_req.method());
        info!("  Headers:");
        for (name, value) in new_req.headers() {
            if let Ok(value_str) = value.to_str() {
                info!("    {}: {}", name, value_str);
            }
        }
        
        // 根据目标选择客户端并发送请求
        let response = if target_host.contains("jbemail.asia") {
            info!("🔧 使用HTTP客户端访问jbemail.asia");
            http_client.request(new_req).await?
        } else {
            info!("🔧 使用HTTPS客户端访问其他域名");
            https_client.request(new_req).await?
        };
        
        info!("✅ 请求转发成功，状态码: {}", response.status());
        
        // 如果是错误响应，记录响应内容
        if response.status().is_server_error() || response.status().is_client_error() {
            let (mut parts, body) = response.into_parts();
            let body_bytes = hyper::body::to_bytes(body).await?;
            if let Ok(body_str) = String::from_utf8(body_bytes.to_vec()) {
                error!("❌ 错误响应内容: {}", body_str);
            }
            // 重新构建响应
            let response = hyper::Response::from_parts(parts, hyper::Body::from(body_bytes));
            return Ok(response);
        }
        
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_proxy_server() {
        let proxy = Arc::new(ProxyServer::new(18888));
        proxy.update_token("test_token_123".to_string()).await;
        
        // 验证 token 已设置
        assert_eq!(proxy.get_token().await, Some("test_token_123".to_string()));
    }
}
