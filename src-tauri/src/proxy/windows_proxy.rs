// Windows 系统代理设置
// 仅代理 Cursor 相关域名

use std::process::Command;
use tracing::{error, info};

/// Windows 代理管理器
pub struct WindowsProxyManager {
    proxy_port: u16,
}

impl WindowsProxyManager {
    pub fn new(proxy_port: u16) -> Self {
        Self { proxy_port }
    }

    /// 设置系统代理（仅针对 Cursor 域名）
    pub fn enable_cursor_proxy(&self) -> Result<(), String> {
        // 创建 PAC 文件内容
        let pac_content = format!(
            r#"function FindProxyForURL(url, host) {{
                // 仅代理 Cursor 相关域名
                if (shExpMatch(host, "*.cursor.sh") || 
                    shExpMatch(host, "*.cursor.com")) {{
                    return "PROXY 127.0.0.1:{}";
                }}
                // 其他请求直连
                return "DIRECT";
            }}"#,
            self.proxy_port
        );

        // 写入 PAC 文件
        let pac_path = std::env::temp_dir().join("cursor_proxy.pac");
        std::fs::write(&pac_path, pac_content).map_err(|e| {
            format!("写入 PAC 文件失败: {}", e)
        })?;

        info!("PAC 文件已创建: {:?}", pac_path);

        // 使用 reg 命令设置代理
        let pac_url = format!("file:///{}", pac_path.display().to_string().replace("\\", "/"));
        
        self.set_registry_proxy(&pac_url)?;

        info!("系统代理已启用（仅 Cursor 域名）");
        Ok(())
    }

    /// 禁用系统代理
    pub fn disable_proxy(&self) -> Result<(), String> {
        // 清除代理设置
        let status = Command::new("reg")
            .args(&[
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                "/v",
                "AutoConfigURL",
                "/t",
                "REG_SZ",
                "/d",
                "",
                "/f",
            ])
            .status()
            .map_err(|e| format!("禁用代理失败: {}", e))?;

        if !status.success() {
            return Err("禁用代理失败".to_string());
        }

        info!("系统代理已禁用");
        Ok(())
    }

    /// 设置注册表代理
    fn set_registry_proxy(&self, pac_url: &str) -> Result<(), String> {
        let status = Command::new("reg")
            .args(&[
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                "/v",
                "AutoConfigURL",
                "/t",
                "REG_SZ",
                "/d",
                pac_url,
                "/f",
            ])
            .status()
            .map_err(|e| format!("设置代理失败: {}", e))?;

        if !status.success() {
            return Err("设置代理失败".to_string());
        }

        // 刷新系统代理设置（通知系统代理已更改）
        self.notify_proxy_change()?;

        Ok(())
    }

    /// 通知系统代理设置已更改
    fn notify_proxy_change(&self) -> Result<(), String> {
        // 通过 PowerShell 刷新代理设置
        let status = Command::new("powershell")
            .args(&[
                "-Command",
                r#"
                $signature = @'
                [DllImport("wininet.dll", SetLastError = true, CharSet = CharSet.Auto)]
                public static extern bool InternetSetOption(IntPtr hInternet, int dwOption, IntPtr lpBuffer, int dwBufferLength);
'@
                $wininet = Add-Type -MemberDefinition $signature -Name WinINet -Namespace PKI -PassThru
                $INTERNET_OPTION_SETTINGS_CHANGED = 39
                $INTERNET_OPTION_REFRESH = 37
                [void]$wininet::InternetSetOption([IntPtr]::Zero, $INTERNET_OPTION_SETTINGS_CHANGED, [IntPtr]::Zero, 0)
                [void]$wininet::InternetSetOption([IntPtr]::Zero, $INTERNET_OPTION_REFRESH, [IntPtr]::Zero, 0)
                "#,
            ])
            .status()
            .map_err(|e| format!("刷新代理设置失败: {}", e))?;

        if !status.success() {
            error!("刷新代理设置失败，可能需要重启浏览器");
        }

        Ok(())
    }
}

impl Drop for WindowsProxyManager {
    fn drop(&mut self) {
        // 清理：禁用代理
        let _ = self.disable_proxy();
    }
}

