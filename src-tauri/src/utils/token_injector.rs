// Token 自动替换注入工具
// 向 Cursor main.js 注入 token 替换代码

use std::fs;
use std::path::PathBuf;
use tracing::info;

const INJECT_MARKER: &str = "/* CURSOR_TOKEN_INJECTOR_START */";
const INJECT_MARKER_END: &str = "/* CURSOR_TOKEN_INJECTOR_END */";

/// Token 注入器
pub struct TokenInjector {
    main_js_path: PathBuf,
    inject_code: String,
}

impl TokenInjector {
    /// 创建注入器实例
    pub fn new(main_js_path: PathBuf) -> Result<Self, String> {
        // 读取注入代码
        let inject_code = include_str!("../../inject_code.js").to_string();
        
        if !main_js_path.exists() {
            return Err(format!("main.js 不存在: {}", main_js_path.display()));
        }
        
        Ok(Self {
            main_js_path,
            inject_code,
        })
    }

    /// 检查是否已经注入
    pub fn is_injected(&self) -> Result<bool, String> {
        let content = fs::read_to_string(&self.main_js_path)
            .map_err(|e| format!("读取 main.js 失败: {}", e))?;
        
        Ok(content.contains(INJECT_MARKER))
    }

    /// 注入 token 替换代码
    pub fn inject(&self) -> Result<(), String> {
        // 检查是否已经注入
        if self.is_injected()? {
            info!("main.js 已经注入过，跳过");
            return Ok(());
        }

        // 读取原始内容
        let original_content = fs::read_to_string(&self.main_js_path)
            .map_err(|e| format!("读取 main.js 失败: {}", e))?;

        // 创建备份
        self.create_backup(&original_content)?;

        // 构造注入代码（添加标记）
        let injection = format!(
            "\n{}\n{}\n{}\n",
            INJECT_MARKER,
            self.inject_code,
            INJECT_MARKER_END
        );

        // 在文件开头注入
        let new_content = format!("{}{}", injection, original_content);

        // 写入新内容
        fs::write(&self.main_js_path, new_content)
            .map_err(|e| format!("写入 main.js 失败: {}", e))?;

        info!("Token 替换代码已成功注入到 main.js");
        Ok(())
    }

    /// 移除注入的代码
    pub fn remove_injection(&self) -> Result<(), String> {
        if !self.is_injected()? {
            info!("main.js 未注入，无需移除");
            return Ok(());
        }

        let content = fs::read_to_string(&self.main_js_path)
            .map_err(|e| format!("读取 main.js 失败: {}", e))?;

        // 查找并移除注入的代码
        let cleaned_content = self.remove_injection_from_content(&content)?;

        // 写回文件
        fs::write(&self.main_js_path, cleaned_content)
            .map_err(|e| format!("写入 main.js 失败: {}", e))?;

        info!("已从 main.js 移除注入的代码");
        Ok(())
    }

    /// 从内容中移除注入代码
    fn remove_injection_from_content(&self, content: &str) -> Result<String, String> {
        let start_idx = content.find(INJECT_MARKER)
            .ok_or("找不到注入标记起始位置")?;
        
        let end_idx = content.find(INJECT_MARKER_END)
            .ok_or("找不到注入标记结束位置")?;

        if start_idx >= end_idx {
            return Err("注入标记位置异常".to_string());
        }

        // 计算要移除的结束位置（包括标记后的换行符）
        let end_pos = end_idx + INJECT_MARKER_END.len();
        let end_pos = if content[end_pos..].starts_with('\n') {
            end_pos + 1
        } else {
            end_pos
        };

        // 拼接移除注入代码后的内容
        let cleaned = format!("{}{}", &content[..start_idx], &content[end_pos..]);
        Ok(cleaned)
    }

    /// 创建备份
    fn create_backup(&self, content: &str) -> Result<(), String> {
        let backup_path = self.main_js_path.with_extension("js.backup.token_injector");
        
        if backup_path.exists() {
            info!("备份文件已存在: {:?}", backup_path);
            return Ok(());
        }

        fs::write(&backup_path, content)
            .map_err(|e| format!("创建备份失败: {}", e))?;

        info!("已创建备份: {:?}", backup_path);
        Ok(())
    }

    /// 从备份恢复
    pub fn restore_from_backup(&self) -> Result<(), String> {
        let backup_path = self.main_js_path.with_extension("js.backup.token_injector");
        
        if !backup_path.exists() {
            return Err("备份文件不存在".to_string());
        }

        let backup_content = fs::read_to_string(&backup_path)
            .map_err(|e| format!("读取备份失败: {}", e))?;

        fs::write(&self.main_js_path, backup_content)
            .map_err(|e| format!("恢复备份失败: {}", e))?;

        // 删除备份文件
        fs::remove_file(&backup_path)
            .map_err(|e| format!("删除备份文件失败: {}", e))?;

        info!("已从备份恢复 main.js");
        Ok(())
    }
}

/// 更新 .cursor_info 文件中的 token
pub fn update_cursor_token(token: &str) -> Result<(), String> {
    let home_dir = dirs::home_dir()
        .ok_or("无法获取用户主目录")?;
    
    let cursor_info_path = home_dir.join(".cursor_info");
    
    fs::write(&cursor_info_path, token.trim())
        .map_err(|e| format!("写入 .cursor_info 失败: {}", e))?;
    
    info!("Token 已更新到 {}", cursor_info_path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_injection_removal() {
        let mut temp_file = NamedTempFile::new().unwrap();
        let original_content = "console.log('original code');";
        temp_file.write_all(original_content.as_bytes()).unwrap();
        temp_file.flush().unwrap();

        let injector = TokenInjector::new(temp_file.path().to_path_buf()).unwrap();
        
        // 测试注入
        assert!(!injector.is_injected().unwrap());
        injector.inject().unwrap();
        assert!(injector.is_injected().unwrap());

        // 测试移除
        injector.remove_injection().unwrap();
        assert!(!injector.is_injected().unwrap());

        // 检查内容是否恢复
        let content = fs::read_to_string(temp_file.path()).unwrap();
        assert_eq!(content, original_content);
    }
}

