// 代理服务器 Tauri 命令

use super::ProxyServer;
use std::sync::Arc;
use tauri::State;
use tokio::sync::RwLock;
use tracing::{error, info};

/// 代理服务器状态管理
pub struct ProxyState {
    pub server: Arc<ProxyServer>,
    pub is_running: Arc<RwLock<bool>>,
}

impl ProxyState {
    pub fn new(port: u16) -> Self {
        Self {
            server: Arc::new(ProxyServer::new(port)),
            is_running: Arc::new(RwLock::new(false)),
        }
    }
}

/// 启动代理服务器
#[tauri::command]
pub async fn start_proxy_server(
    state: State<'_, ProxyState>,
) -> Result<String, String> {
    let mut is_running = state.is_running.write().await;
    
    if *is_running {
        return Ok("代理服务器已经在运行中".to_string());
    }

    info!("准备启动代理服务器...");
    
    let server = state.server.clone();
    let is_running_flag = state.is_running.clone();
    
    // 在后台任务中启动代理服务器
    tokio::spawn(async move {
        match server.start().await {
            Ok(_) => {
                info!("代理服务器已停止");
            }
            Err(e) => {
                error!("代理服务器错误: {}", e);
            }
        }
        
        // 标记为未运行
        let mut flag = is_running_flag.write().await;
        *flag = false;
    });

    *is_running = true;
    Ok("代理服务器已启动".to_string())
}

/// 更新代理服务器的 token
#[tauri::command]
pub async fn update_proxy_token(
    state: State<'_, ProxyState>,
    token: String,
) -> Result<String, String> {
    info!("更新代理服务器 token");
    state.server.update_token(token).await;
    Ok("Token 已更新".to_string())
}

/// 获取代理服务器状态
#[tauri::command]
pub async fn get_proxy_status(
    state: State<'_, ProxyState>,
) -> Result<serde_json::Value, String> {
    let is_running = *state.is_running.read().await;
    let has_token = state.server.get_token().await.is_some();
    
    Ok(serde_json::json!({
        "running": is_running,
        "has_token": has_token,
        "port": 18888,
    }))
}

/// 设置系统代理（Windows）
#[cfg(target_os = "windows")]
#[tauri::command]
pub async fn enable_system_proxy() -> Result<String, String> {
    use super::windows_proxy::WindowsProxyManager;
    
    let proxy_manager = WindowsProxyManager::new(18888);
    proxy_manager.enable_cursor_proxy()?;
    
    Ok("系统代理已启用（仅 Cursor 域名）".to_string())
}

/// 禁用系统代理（Windows）
#[cfg(target_os = "windows")]
#[tauri::command]
pub async fn disable_system_proxy() -> Result<String, String> {
    use super::windows_proxy::WindowsProxyManager;
    
    let proxy_manager = WindowsProxyManager::new(18888);
    proxy_manager.disable_proxy()?;
    
    Ok("系统代理已禁用".to_string())
}

/// macOS/Linux 暂不支持自动配置
#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub async fn enable_system_proxy() -> Result<String, String> {
    Err("macOS/Linux 需要手动配置系统代理".to_string())
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub async fn disable_system_proxy() -> Result<String, String> {
    Err("macOS/Linux 需要手动配置系统代理".to_string())
}

