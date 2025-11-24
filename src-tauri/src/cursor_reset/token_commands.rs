// Token 注入相关命令

use crate::database::Database;
use crate::utils::token_injector::{TokenInjector, update_cursor_token};
use tauri::State;
use tracing::info;

/// 注入 token 替换代码到 main.js
#[tauri::command]
pub async fn inject_token_replacer(db: State<'_, Database>) -> Result<bool, String> {
    info!("开始注入 token 替换代码");
    
    // 获取 main.js 路径
    let main_js_path = get_main_js_path(&db)?;
    
    // 创建注入器
    let injector = TokenInjector::new(main_js_path)?;
    
    // 执行注入
    injector.inject()?;
    
    Ok(true)
}

/// 移除注入的代码
#[tauri::command]
pub async fn remove_token_injector(db: State<'_, Database>) -> Result<bool, String> {
    info!("开始移除 token 注入代码");
    
    let main_js_path = get_main_js_path(&db)?;
    let injector = TokenInjector::new(main_js_path)?;
    
    injector.remove_injection()?;
    
    Ok(true)
}

/// 检查是否已注入
#[tauri::command]
pub async fn check_token_injector_status(db: State<'_, Database>) -> Result<bool, String> {
    let main_js_path = get_main_js_path(&db)?;
    let injector = TokenInjector::new(main_js_path)?;
    
    injector.is_injected()
}

/// 更新 Cursor token（写入 .cursor_info 文件）
#[tauri::command]
pub async fn update_token(token: String) -> Result<bool, String> {
    info!("更新 Cursor token");
    
    update_cursor_token(&token)?;
    
    info!("Token 更新成功，下次 Cursor 请求将自动使用新 token");
    Ok(true)
}

/// 恢复 main.js 备份
#[tauri::command]
pub async fn restore_main_js_backup(db: State<'_, Database>) -> Result<bool, String> {
    info!("恢复 main.js 备份");
    
    let main_js_path = get_main_js_path(&db)?;
    let injector = TokenInjector::new(main_js_path)?;
    
    injector.restore_from_backup()?;
    
    Ok(true)
}

/// 获取 main.js 路径
fn get_main_js_path(db: &Database) -> Result<std::path::PathBuf, String> {
    use crate::utils::paths::AppPaths;
    
    let paths = AppPaths::new_with_db(Some(db))
        .map_err(|e| format!("获取应用路径失败: {}", e))?;
    
    paths.main_js
        .ok_or_else(|| "未找到 main.js 路径".to_string())
}

/// 一键切换账号（更新 token + 通知）
#[tauri::command]
pub async fn switch_account_seamless(
    email: String,
    token: String,
    db: State<'_, Database>,
) -> Result<String, String> {
    info!("无感切换账号: {}", email);
    
    // 1. 检查是否已注入
    let main_js_path = get_main_js_path(&db)?;
    let injector = TokenInjector::new(main_js_path)?;
    
    if !injector.is_injected()? {
        return Err("请先注入 token 替换代码".to_string());
    }
    
    // 2. 更新 token
    update_cursor_token(&token)?;
    
    // 3. 保存账号信息到历史记录
    use crate::api::interceptor::save_cursor_token_to_history;
    let machine_id = "default"; // 或从其他地方获取
    save_cursor_token_to_history(&db, &email, &token, machine_id).await?;
    
    info!("账号切换成功: {}, token 已更新", email);
    Ok(format!("账号已切换到: {}", email))
}

