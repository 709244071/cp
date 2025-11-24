// Cursor API 代理服务器
// 拦截并替换 token

pub mod windows_proxy;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{error, info, warn};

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

        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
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
        use hyper::header::{HeaderValue, AUTHORIZATION};
        use hyper::{Body, Client, Response, StatusCode};

        let uri = req.uri().clone();
        let method = req.method().clone();
        let host = uri.host().unwrap_or("unknown");

        info!("📨 代理请求: {} {} (Host: {})", method, uri.path(), host);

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

        // 转发请求
        match Self::forward_request(req).await {
            Ok(response) => {
                info!("✅ 请求转发成功，状态码: {}", response.status());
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

        // 创建支持 HTTPS 的客户端
        let https = HttpsConnector::new();
        let client = Client::builder().build::<_, hyper::Body>(https);

        // 重建 URI（需要完整的 URL）
        let uri = req.uri().clone();
        let target_uri = if uri.scheme().is_none() {
            // 如果没有 scheme，使用 https
            let host = uri.authority()
                .map(|a| a.as_str())
                .unwrap_or("api2.cursor.sh");
            let path = uri.path_and_query()
                .map(|p| p.as_str())
                .unwrap_or("/");
            
            format!("https://{}{}", host, path).parse::<Uri>()?
        } else {
            uri
        };

        let (mut parts, body) = req.into_parts();
        parts.uri = target_uri;

        let new_req = hyper::Request::from_parts(parts, body);
        let response = client.request(new_req).await?;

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
