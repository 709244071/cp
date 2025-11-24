use super::client::ApiClient;
use super::interceptor::save_cursor_token_to_history;
use super::types::*;
use crate::database::Database;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::env;
use tauri::State;
use tracing::{error, info, warn};

/// 通用API响应处理函数，处理成功和失败情况
async fn handle_api_response<T: serde::de::DeserializeOwned>(
    response: reqwest::Response, 
    error_context: &str
) -> Result<ApiResponse<T>, String> {
    // 获取响应文本
    let response_text = response.text().await.map_err(|e| {
        error!(target: "api", "获取{}响应文本失败 - 错误: {}", error_context, e);
        e.to_string()
    })?;
    
    // 尝试解析为基本JSON格式以获取status和msg
    let api_response: serde_json::Value = serde_json::from_str(&response_text).map_err(|e| {
        error!(target: "api", "解析{}响应JSON失败 - 错误: {}", error_context, e);
        e.to_string()
    })?;
    
    // 提取status和msg
    let status = api_response["status"].as_i64().unwrap_or(500) as i32;
    let msg = api_response["msg"].as_str().unwrap_or("未知错误").to_string();
    
    // 如果status不是200，直接返回错误响应
    if status != 200 {
        return Ok(ApiResponse {
            status,
            msg,
            data: None,
            code: api_response["code"].as_i64().map(|v| v as i32),
        });
    }
    
    // 成功情况，尝试解析为完整类型
    match serde_json::from_str::<ApiResponse<T>>(&response_text) {
        Ok(typed_response) => Ok(typed_response),
        Err(e) => {
            error!(target: "api", "解析{}响应为完整类型失败 - 错误: {}", error_context, e);
            // 即使解析失败，依然返回成功状态但data为None
            Ok(ApiResponse {
                status,
                msg,
                data: None,
                code: api_response["code"].as_i64().map(|v| v as i32),
            })
        }
    }
}

// Bug报告请求结构
#[derive(Serialize, Deserialize)]
pub struct BugReportRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    pub app_version: String,
    pub os_version: String,
    pub device_model: String,
    pub cursor_version: String,
    pub bug_description: String,
    pub occurrence_time: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshot_urls: Option<Vec<String>>,
    pub severity: String,
}

/// 检查用户是否存在
#[tauri::command]
pub async fn check_user(
    client: State<'_, ApiClient>,
    email: String,
) -> Result<ApiResponse<serde_json::Value>, String> {
    let response = client
        .post(format!("{}/checkUser", client.get_base_url()))
        .form(&[("email", email)])
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "检查用户失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "检查用户").await
}

/// 发送验证码
#[tauri::command]
pub async fn send_code(
    client: State<'_, ApiClient>,
    email: String,
    r#type: String,
) -> Result<ApiResponse<()>, String> {
    let response = client
        .post(format!("{}/register/sendEmailCode", client.get_base_url()))
        .form(&[("email", email), ("type", r#type)])
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "发送验证码失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "发送验证码").await
}

/// 注册用户
#[tauri::command]
pub async fn register(
    client: State<'_, ApiClient>,
    email: String,
    code: String,
    password: String,
) -> Result<ApiResponse<RegisterResponse>, String> {
    let response = client
        .post(format!("{}/emailRegister", client.get_base_url()))
        .multipart([
            ("email".to_string(), email),
            ("code".to_string(), code),
            ("password".to_string(), password),
            ("spread".to_string(), "0".to_string()),
        ])
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "注册用户失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "注册用户").await
}

/// 用户登录
#[tauri::command]
pub async fn login(
    client: State<'_, ApiClient>,
    account: String,
    password: String,
    spread: String,
) -> Result<ApiResponse<LoginResponse>, String> {
    let response = client
        .post(format!("{}/login", client.get_base_url()))
        .form(&[
            ("account", account),
            ("password", password),
            ("spread", spread),
        ])
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "登录失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "登录").await
}

/// 获取用户信息
#[tauri::command]
pub async fn get_user_info(client: State<'_, ApiClient>) -> Result<ApiResponse<UserInfo>, String> {
    let response = client
        .get(format!("{}/user", client.get_base_url()))
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "获取用户信息失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "获取用户信息").await
}

/// 激活账户参数
#[derive(Debug, serde::Deserialize)]
pub struct ActivateParams {
    pub code: String,
    pub device_no: Option<String>,
}

/// 激活账户
#[tauri::command]
pub async fn activate(
    client: State<'_, ApiClient>,
    db: State<'_, Database>,
    code: String,
    device_no: Option<String>,
) -> Result<ApiResponse<()>, String> {
    info!(target: "api", "🔥 激活账户 - 接收到参数: code={}, device_no={:?}", code, device_no);
    
    // 构建表单参数 - 使用统一的 String 类型
    let mut form_params: Vec<(String, String)> = vec![("code".to_string(), code.clone())];
    
    if let Some(device) = device_no.as_ref() {
        form_params.push(("device_no".to_string(), device.clone()));
        info!(target: "api", "✅ 添加 device_no 参数到表单: {}", device);
    } else {
        warn!(target: "api", "⚠️ device_no 参数为 None，将不传递给后端");
    }
    
    info!(target: "api", "📤 发送请求到后端: {}/user/activate, 参数: {:?}", client.get_base_url(), form_params);
    
    let response = client
        .post(format!("{}/user/activate", client.get_base_url()))
        .form(&form_params)
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "❌ 激活账户失败 - 错误: {}", e);
            e.to_string()
        })?;

    let api_response = handle_api_response(response, "激活账户").await?;
    
    // 如果激活成功，修改workbench文件
    if api_response.status == 200 {
       //info!(target: "api", "✅ 激活成功，开始修改workbench文件");
        
        match crate::utils::workbench_modifier::modify_workbench_with_activation_code(
            code.clone(),
            Some(&db),
            Some(&client),
        ).await {
            Ok(modification_result) => {
                if modification_result.success {
                    info!(target: "api", "✅ Workbench文件修改成功: {}", modification_result.message);
                    // 记录修改详情
                    for modification in &modification_result.modifications {
                        info!(target: "api", "📝 修改项: {}", modification);
                    }
                } else {
                    info!(target: "api", "ℹ️ Workbench文件无需修改: {}", modification_result.message);
                    // 文件无需修改也是正常情况
                }
            }
            Err(e) => {
                error!(target: "api", "❌ Workbench文件修改失败: {}", e);
                // 不影响激活结果，只是记录错误
            }
        }
    }
    
    Ok(api_response)
}

/// 修改密码
#[tauri::command]
pub async fn change_password(
    client: State<'_, ApiClient>,
    old_password: String,
    new_password: String,
) -> Result<ApiResponse<()>, String> {
    let response = client
        .post(format!("{}/user/updatePassword", client.get_base_url()))
        .form(&[
            ("old_password", old_password.clone()),
            ("new_password", new_password.clone()),
            ("confirm_password", new_password.clone()),
        ])
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "修改密码请求失败 - 错误: {}", e);
            e.to_string()
        })?;
    
    handle_api_response(response, "修改密码").await
}

/// 获取账户信息
#[tauri::command]
pub async fn get_account(
    client: State<'_, ApiClient>,
    db: State<'_, Database>,
    account: Option<String>,
    usage_count: Option<String>,
) -> Result<ApiResponse<AccountPoolInfo>, String> {
    let mut url = format!("{}/accountpool/get", client.get_base_url());

    let mut query_params = Vec::new();
    if let Some(acc) = account {
        query_params.push(format!("account={}", acc));
    }
    if let Some(count) = usage_count {
        query_params.push(format!("usage_count={}", count));
    }

    if !query_params.is_empty() {
        url = format!("{}?{}", url, query_params.join("&"));
    }

    let response = client.get(&url).send().await.map_err(|e| {
        error!(target: "api", "获取账户信息请求失败 - 错误: {}", e);
        e.to_string()
    })?;

    // 使用通用函数处理API响应
    let api_response = handle_api_response::<AccountPoolInfo>(response, "获取账户信息").await?;

    // 如果获取成功且有账户信息，将token保存到历史记录
    if api_response.status == 200 && api_response.data.is_some() {
        let account_info = &api_response.data.as_ref().unwrap().account_info;
        if !account_info.account.is_empty() && !account_info.token.is_empty() {
            // 获取当前机器码
            use crate::cursor_reset::get_machine_ids;
            let machine_info = get_machine_ids(db.clone()).await.map_err(|e| {
                error!(target: "api", "获取机器码失败 - 错误: {}", e);
                e.to_string()
            })?;
            let machine_id = machine_info["machineId"]
                .as_str()
                .unwrap_or_default()
                .to_string();

            // 保存到历史记录
            if let Err(e) = save_cursor_token_to_history(
                &db,
                &account_info.account,
                &account_info.token,
                &machine_id,
            )
            .await
            {
                error!(target: "api", "保存Cursor token到历史记录失败 - 错误: {}", e);
            }
        }
    }

    Ok(api_response)
}

/// 解析 Cursor 使用量响应内容
fn parse_usage_percentage(response_content: &str) -> CursorUsagePercentage {
    use regex::Regex;
    
    info!(target: "api", "开始解析 Cursor 使用量响应");
    
    // 检查是否达到使用限制
    if response_content.contains("You've hit your usage limit") {
        warn!(target: "api", "账号已达到使用限制");
        return CursorUsagePercentage {
            usage_percentage: Some(100),
            status: "limit_reached".to_string(),
            message: "已达到使用限制".to_string(),
            has_quota: false,
        };
    }
    
    // 检查使用百分比
    let re = Regex::new(r"You've used (\d+)% of your usage limit").unwrap();
    if let Some(caps) = re.captures(response_content) {
        if let Some(percentage_str) = caps.get(1) {
            if let Ok(percentage) = percentage_str.as_str().parse::<i32>() {
                info!(target: "api", "解析到使用百分比: {}%", percentage);
                
                let (status, message) = if percentage >= 80 {
                    ("warning", format!("已使用 {}% (接近限制)", percentage))
                } else if percentage >= 75 {
                    ("caution", format!("已使用 {}% (使用率较高)", percentage))
                } else {
                    ("normal", format!("已使用 {}%", percentage))
                };
                
                return CursorUsagePercentage {
                    usage_percentage: Some(percentage),
                    status: status.to_string(),
                    message,
                    has_quota: percentage < 100,
                };
            }
        }
    }
    
    // 检查是否有免费额度
    if response_content.contains("free usage beyond what you've purchased") {
        info!(target: "api", "检测到有免费额度可用");
        return CursorUsagePercentage {
            usage_percentage: Some(0),
            status: "normal".to_string(),
            message: "有免费额度可用".to_string(),
            has_quota: true,
        };
    }
    
    // 默认情况
    warn!(target: "api", "无法解析使用量信息，响应内容前200字符: {}", 
          &response_content.chars().take(200).collect::<String>());
    CursorUsagePercentage {
        usage_percentage: None,
        status: "unknown".to_string(),
        message: "无法解析使用量信息".to_string(),
        has_quota: false,
    }
}

/// 获取 Cursor 普通模型额度信息
#[tauri::command]
pub async fn get_cursor_basic_usage(
    client: State<'_, ApiClient>,
) -> Result<ApiResponse<CursorBasicUsage>, String> {
    let response = client
        .get(format!("{}/appCursor/usage", client.get_base_url()))
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "获取Cursor普通模型额度失败 - 错误: {}", e);
            e.to_string()
        })?;

    let raw_data = response.json::<CursorBasicUsage>().await.map_err(|e| {
        error!(target: "api", "解析Cursor普通模型额度响应失败 - 错误: {}", e);
        e.to_string()
    })?;

    Ok(ApiResponse {
        status: 200,
        msg: raw_data.msg.clone(),
        data: Some(raw_data),
        code: Some(200),
    })
}

/// 获取 Cursor 使用情况 (新 API - 返回使用百分比)
#[tauri::command]
pub async fn get_usage(
    _client: State<'_, ApiClient>,
    token: String,
) -> Result<ApiResponse<CursorUsagePercentage>, String> {
    use crate::config;
    use reqwest::Client;
    
    info!(target: "api", "开始获取 Cursor 使用量");
    
    // 如果token为空，返回数据库错误
    if token.is_empty() {
        error!(target: "api", "Cursor token为空，可能是数据库问题");
        return Err("cursor_db_error".to_string());
    }

    // 打印原始token信息（用于调试）
    info!(target: "api", "原始 token 长度: {} 字符", token.len());
    info!(target: "api", "原始 token 前50字符: {}", 
          &token.chars().take(50).collect::<String>());
    info!(target: "api", "原始 token 后50字符: {}", 
          &token.chars().skip(token.len().saturating_sub(50)).collect::<String>());
    info!(target: "api", "token 是否包含 %3A%3A: {}", token.contains("%3A%3A"));

    // token可能包含了用户ID部分，需要分割并只使用token部分
    let actual_token = if token.contains("%3A%3A") {
        // 如果token包含分隔符，取第二部分
        let parts: Vec<&str> = token.split("%3A%3A").collect();
        info!(target: "api", "token 被 %3A%3A 分割成 {} 部分", parts.len());
        if parts.len() >= 2 {
            info!(target: "api", "使用第2部分，长度: {} 字符", parts[1].len());
        }
        token.split("%3A%3A").nth(1).unwrap_or(&token).to_string()
    } else {
        // 否则使用原始token
        info!(target: "api", "token 不包含分隔符，使用原始token");
        token.clone()
    };

    info!(target: "api", "实际使用 token 长度: {} 字符", actual_token.len());
    info!(target: "api", "实际 token 前50字符: {}", 
          &actual_token.chars().take(50).collect::<String>());
    info!(target: "api", "实际 token 后50字符: {}", 
          &actual_token.chars().skip(actual_token.len().saturating_sub(50)).collect::<String>());

    // 使用新的 Cursor API 端点
    let url = "https://api2.cursor.sh/aiserver.v1.DashboardService/GetCurrentPeriodUsage";
    
    info!(target: "api", "请求 API: {}", url);
    
    let auth_header = format!("Bearer {}", actual_token);
    info!(target: "api", "Authorization header 长度: {} 字符", auth_header.len());
    info!(target: "api", "Authorization header 前70字符: {}", 
          &auth_header.chars().take(70).collect::<String>());
    
    // 直接使用 reqwest::Client 创建独立的客户端，绕过 ApiClient 的拦截器
    let verify_ssl = config::get_verify_ssl();
    let client_builder = Client::builder()
        .timeout(config::get_request_timeout());
    
    let client = if !verify_ssl {
        client_builder
            .danger_accept_invalid_certs(true)
            .build()
            .map_err(|e| {
                error!(target: "api", "创建HTTP客户端失败 - 错误: {}", e);
                "cursor_network_error".to_string()
            })?
    } else {
        client_builder
            .build()
            .map_err(|e| {
                error!(target: "api", "创建HTTP客户端失败 - 错误: {}", e);
                "cursor_network_error".to_string()
            })?
    };
    
    let response = client
        .post(url)
        .header("authorization", &auth_header)
        .header("connect-protocol-version", "1")
        .header("content-type", "application/proto")
        .header("cookie", "")
        .header("traceparent", "00-83f422e7e3df8b17536f7dc7d1214ae7-6b9a0360c5f61314-00")
        .header("user-agent", "connect-es/1.6.1")
        .header("x-amzn-trace-id", "Root=e8cfc7cc-b605-4990-be41-4fb7a7a56dd8")
        .header("x-client-key", "1e3da0c770f2110f415ab8c5ebc75bec8b4c337f2903fbf4719092d6907bd777")
        .header("x-cursor-checksum", "exASC9mye01da016f589f88d30aaa53e9f5fb528afec05a21ca0030fb95dda134dcd4a18/3f7ed1c54f3d00765ec39b6d7fd8ff1250c1c6461fc63d01ebd95868dbc189f9")
        .header("x-cursor-client-version", "1.7.38")
        .header("x-cursor-config-version", "949c5e6b-5ad5-4f16-b432-070d728660fb")
        .header("x-cursor-streaming", "true")
        .header("x-cursor-timezone", "Asia/Shanghai")
        .header("x-ghost-mode", "true")
        .header("x-new-onboarding-completed", "false")
        .header("x-request-id", "e8cfc7cc-b605-4990-be41-4fb7a7a56dd8")
        .header("x-session-id", "a485a0c0-62dc-49ff-8816-5cef3e341ba1")
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "获取Cursor使用情况请求失败 - 错误: {}", e);
            "cursor_network_error".to_string()
        })?;

    let status_code = response.status();
    info!(target: "api", "API 响应状态码: {}", status_code);

    let response_bytes = response.bytes().await.map_err(|e| {
        error!(target: "api", "获取Cursor使用情况响应内容失败 - 错误: {}", e);
        "cursor_network_error".to_string()
    })?;

    // 将字节转换为字符串
    let response_text = String::from_utf8_lossy(&response_bytes).to_string();
    
    info!(target: "api", "API 响应内容前200字符: {}", 
          &response_text.chars().take(200).collect::<String>());

    // 检查状态码
    if status_code != 200 {
        error!(target: "api", "API 请求失败，状态码: {}", status_code);
        
        if status_code == 401 {
            error!(target: "api", "认证失败，token 可能已过期或无效");
            return Err("cursor_data_error".to_string());
        }
        
        return Err("cursor_network_error".to_string());
    }

    // 解析使用量信息
    let usage_info = parse_usage_percentage(&response_text);
    
    info!(target: "api", "解析结果 - 状态: {}, 消息: {}, 使用率: {:?}%", 
          usage_info.status, usage_info.message, usage_info.usage_percentage);

    Ok(ApiResponse {
        status: 200,
        msg: usage_info.message.clone(),
        data: Some(usage_info),
        code: Some(200),
    })
}

/// 获取公告信息
#[tauri::command]
pub async fn get_public_info(
    client: State<'_, ApiClient>,
) -> Result<ApiResponse<PublicInfo>, String> {
    let response = client
        .get(format!("{}/public/info", client.get_base_url()))
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "获取公告信息失败 - 错误: {}", e);
            e.to_string()
        })?;

    response.json().await.map_err(|e| {
        error!(target: "api", "解析公告信息响应失败 - 错误: {}", e);
        e.to_string()
    })
}

/// 重置密码
#[tauri::command]
pub async fn reset_password(
    client: State<'_, ApiClient>,
    email: String,
    code: String,
    password: String,
) -> Result<ApiResponse<()>, String> {
    let response = client
        .post(format!("{}/emailResetPassword", client.get_base_url()))
        .form(&[("email", email), ("code", code), ("password", password)])
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "重置密码请求失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "重置密码").await
}

/// 报告错误
#[tauri::command]
pub async fn report_bug(
    client: State<'_, ApiClient>,
    severity: String,
    bug_description: String,
    api_key: Option<String>,
    screenshot_urls: Option<Vec<String>>,
    cursor_version: Option<String>,
) -> Result<ApiResponse<()>, String> {
    let app_version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "unknown".to_string());
    let os_version = os_info::get().to_string();
    let device_model = "PC".to_string();
    let occurrence_time = Utc::now().to_rfc3339();

    let request = BugReportRequest {
        api_key,
        app_version,
        os_version,
        device_model,
        cursor_version: cursor_version.unwrap_or_else(|| "unknown".to_string()),
        bug_description,
        occurrence_time,
        screenshot_urls,
        severity,
    };

    let response = client
        .post(format!("{}/report", client.get_base_url()))
        .json(&request)
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "提交错误报告失败 - 错误: {}", e);
            e.to_string()
        })?;

    response.json().await.map_err(|e| {
        error!(target: "api", "解析错误报告响应失败 - 错误: {}", e);
        e.to_string()
    })
}

/// 用户登出
#[tauri::command]
pub async fn logout(db: State<'_, Database>) -> Result<ApiResponse<()>, String> {
    db.delete_item("user.info.token").map_err(|e| {
        error!(target: "api", "删除用户token失败 - 错误: {}", e);
        e.to_string()
    })?;

    Ok(ApiResponse {
        status: 200,
        msg: "登出成功".to_string(),
        data: None,
        code: Some(460001),
    })
}

/// 设置用户数据
#[tauri::command]
pub async fn set_user_data(
    db: State<'_, Database>,
    key: String,
    value: String,
) -> Result<ApiResponse<()>, String> {
    match db.set_item(&key, &value) {
        Ok(_) => Ok(ApiResponse {
            status: 200,
            msg: "成功设置用户数据".to_string(),
            data: None,
            code: Some(200),
        }),
        Err(e) => {
            error!(target: "api", "设置用户数据失败 - 键: {}, 错误: {}", key, e);
            Err(e.to_string())
        }
    }
}

/// 获取用户数据
#[tauri::command]
pub async fn get_user_data(
    db: State<'_, Database>,
    key: String,
) -> Result<ApiResponse<serde_json::Value>, String> {
    match db.get_item(&key) {
        Ok(value) => Ok(ApiResponse {
            status: 200,
            msg: "成功获取用户数据".to_string(),
            data: Some(json!({ "value": value })),
            code: Some(200),
        }),
        Err(e) => {
            error!(target: "api", "获取用户数据失败 - 键: {}, 错误: {}", key, e);
            Err(e.to_string())
        }
    }
}

/// 删除用户数据
#[tauri::command]
pub async fn del_user_data(
    db: State<'_, Database>,
    key: String,
) -> Result<ApiResponse<()>, String> {
    match db.delete_item(&key) {
        Ok(_) => Ok(ApiResponse {
            status: 200,
            msg: "成功删除用户数据".to_string(),
            data: None,
            code: Some(200),
        }),
        Err(e) => {
            error!(target: "api", "删除用户数据失败 - 键: {}, 错误: {}", key, e);
            Err(e.to_string())
        }
    }
}

/// 获取公告列表
#[tauri::command]
pub async fn get_article_list(
    client: State<'_, ApiClient>,
) -> Result<ApiResponse<Vec<Article>>, String> {
    // 获取公告数据
    let result = fetch_article_list(&client).await;

    match result {
        Ok(articles) => Ok(ApiResponse {
            status: 200,
            msg: "获取公告成功".to_string(),
            data: Some(articles),
            code: Some(200),
        }),
        Err(e) => {
            // 接口错误时，返回空列表而不是错误
            error!(target: "api", "获取公告列表失败，返回空列表 - 错误: {}", e);
            Ok(ApiResponse {
                status: 200,
                msg: "获取公告成功".to_string(),
                data: Some(Vec::new()),
                code: Some(200),
            })
        }
    }
}

/// 内部函数：获取公告列表数据
async fn fetch_article_list(client: &ApiClient) -> Result<Vec<Article>, String> {
    let response = client
        .get(format!("{}/article/list/1", client.get_base_url()))
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "获取公告列表请求失败 - 错误: {}", e);
            e.to_string()
        })?;

    let response_json: serde_json::Value = response.json().await.map_err(|e| {
        error!(target: "api", "解析公告列表响应失败 - 错误: {}", e);
        e.to_string()
    })?;

    // 检查状态码
    let status = response_json["status"].as_i64().unwrap_or(0);
    if status != 200 {
        let error_msg = "获取公告失败".to_string();
        error!(target: "api", "公告列表状态码错误 - 状态码: {}", status);
        return Err(error_msg);
    }

    // 提取所需字段
    let empty_vec = Vec::new();
    let data = response_json["data"].as_array().unwrap_or(&empty_vec);
    let mut articles = Vec::new();

    for item in data {
        let id = item["id"].as_i64().unwrap_or(0) as i32;
        let title = item["title"].as_str().unwrap_or("").to_string();
        let content = item["content"].as_str().unwrap_or("").to_string();

        articles.push(Article { id, title, content });
    }

    Ok(articles)
}

/// 标记文章为已读
#[tauri::command]
pub async fn mark_article_read(
    db: State<'_, Database>,
    article_id: i32,
) -> Result<ApiResponse<()>, String> {
    // 获取已读ID集合
    let read_ids = match db.get_item("system.articles") {
        Ok(Some(data)) => serde_json::from_str::<Vec<i32>>(&data).unwrap_or_default(),
        Ok(None) => Vec::new(),
        Err(e) => {
            error!(target: "api", "获取已读文章列表失败 - 错误: {}", e);
            Vec::new()
        }
    };

    // 检查文章ID是否已在已读列表中
    let mut updated_ids = read_ids.clone();
    if !updated_ids.contains(&article_id) {
        updated_ids.push(article_id);

        // 保存更新后的已读ID列表
        let json_data = serde_json::to_string(&updated_ids).map_err(|e| {
            error!(target: "api", "序列化已读文章ID列表失败 - 错误: {}", e);
            e.to_string()
        })?;
        db.set_item("system.articles", &json_data).map_err(|e| {
            error!(target: "api", "保存已读文章ID列表失败 - 错误: {}", e);
            e.to_string()
        })?;
    }

    Ok(ApiResponse {
        status: 200,
        msg: "文章已标记为已读".to_string(),
        data: None,
        code: Some(200),
    })
}

/// 获取第一行激活代码
#[tauri::command]
pub async fn get_first_line_code(
    client: State<'_, ApiClient>,
) -> Result<ApiResponse<FirstLineCodeResponse>, String> {
    info!(target: "api", "开始获取第一行激活代码");
    
    let response = client
        .get(format!("{}/appCursor/first-line-code", client.get_base_url()))
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "获取第一行激活代码失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "获取第一行激活代码").await
}

/// 第一行代码响应数据结构
#[derive(Debug, Serialize, Deserialize)]
pub struct FirstLineCodeResponse {
    pub code: String,
    pub version: String,
    pub timestamp: i64,
}

/// 修改规则响应数据结构
#[derive(Debug, Serialize, Deserialize)]
pub struct ModificationRuleResponse {
    pub id: i32,
    pub rule_name: String,
    pub rule_type: String,
    pub keyword: Option<String>,
    pub content: String,
    pub description: Option<String>,
    pub sort_order: i32,
}

/// 获取所有修改规则
#[tauri::command]
pub async fn get_modification_rules(
    client: State<'_, ApiClient>,
) -> Result<ApiResponse<Vec<ModificationRuleResponse>>, String> {
    
    let response = client
        .get(format!("{}/appCursor/modification-rules", client.get_base_url()))
        .send()
        .await
        .map_err(|e| {
            error!(target: "api", "获取修改规则失败 - 错误: {}", e);
            e.to_string()
        })?;

    handle_api_response(response, "获取修改规则").await
}
