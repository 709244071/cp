use std::net::SocketAddr;
use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Client, Method, Request, Response, Server, StatusCode, Uri};
use hyper::header::{HeaderValue, USER_AGENT, ACCEPT, REFERER, ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_HEADERS};
use tokio;
use std::convert::Infallible;
use std::str::FromStr;
use log::{info, error, warn};

pub struct ProxyServer {
    port: u16,
    target_host: String,
}

impl ProxyServer {
    pub fn new(port: u16, target_host: String) -> Self {
        Self { port, target_host }
    }

    pub async fn start(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let addr = SocketAddr::from(([0, 0, 0, 0], self.port));
        let target_host = self.target_host.clone();
        
        info!("启动代理服务器在 http://0.0.0.0:{}", self.port);
        info!("转发目标: {}", target_host);

        let client = Client::new();

        let make_svc = make_service_fn(move |_conn| {
            let client = client.clone();
            let target_host = target_host.clone();
            
            async move {
                Ok::<_, Infallible>(service_fn(move |req| {
                    let client = client.clone();
                    let target_host = target_host.clone();
                    
                    async move {
                        handle_request(req, client, target_host).await
                    }
                }))
            }
        });

        let server = Server::bind(&addr).serve(make_svc);
        
        if let Err(e) = server.await {
            error!("代理服务器错误: {}", e);
        }
        
        Ok(())
    }
}

async fn handle_request(
    req: Request<Body>,
    client: Client<hyper::client::HttpConnector>,
    target_host: String,
) -> Result<Response<Body>, Infallible> {
    // 处理CORS预检请求
    if req.method() == Method::OPTIONS {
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

    // 构建目标URL
    let path_and_query = req.uri().path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");
    
    let target_url = format!("http://{}{}", target_host, path_and_query);
    info!("转发到: {}", target_url);

    match Uri::from_str(&target_url) {
        Ok(target_uri) => {
            // 转发请求头
            let mut builder = Request::builder()
                .method(req.method().clone())
                .uri(target_uri);

            // 转发关键头信息
            if let Some(user_agent) = req.headers().get(USER_AGENT) {
                builder = builder.header(USER_AGENT, user_agent);
            }
            if let Some(accept) = req.headers().get(ACCEPT) {
                builder = builder.header(ACCEPT, accept);
            }
            builder = builder.header(
                REFERER, 
                req.headers().get(REFERER)
                    .and_then(|h| h.to_str().ok())
                    .unwrap_or(&format!("http://{}/", target_host))
                    .parse::<HeaderValue>()
                    .unwrap_or_else(|_| HeaderValue::from_static(&format!("http://{}/", target_host)))
            );

            // 构建转发请求
            let forward_req = match builder.body(req.into_body()) {
                Ok(req) => req,
                Err(e) => {
                    error!("构建转发请求失败: {}", e);
                    let error_response = Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Body::from(format!("构建转发请求失败: {}", e)))
                        .unwrap();
                    return Ok(error_response);
                }
            };

            // 发送转发请求
            match client.request(forward_req).await {
                Ok(mut forward_res) => {
                    info!("目标服务器响应状态: {}", forward_res.status());
                    
                    // 添加CORS头
                    forward_res.headers_mut().insert(
                        ACCESS_CONTROL_ALLOW_ORIGIN, 
                        HeaderValue::from_static("*")
                    );
                    forward_res.headers_mut().insert(
                        ACCESS_CONTROL_ALLOW_METHODS, 
                        HeaderValue::from_static("*")
                    );
                    forward_res.headers_mut().insert(
                        ACCESS_CONTROL_ALLOW_HEADERS, 
                        HeaderValue::from_static("*")
                    );

                    Ok(forward_res)
                }
                Err(e) => {
                    error!("转发错误: {}", e);
                    let error_response = Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Body::from(format!("代理转发失败: {}", e)))
                        .unwrap();
                    Ok(error_response)
                }
            }
        }
        Err(e) => {
            error!("无效的目标URL: {}", e);
            let error_response = Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from(format!("无效的目标URL: {}", e)))
                .unwrap();
            Ok(error_response)
        }
    }
}
