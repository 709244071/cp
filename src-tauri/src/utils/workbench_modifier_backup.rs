use crate::database::Database;
use crate::utils::paths::AppPaths;
use crate::api::client::ApiClient;
use std::fs;
use tracing::{info, warn};

/// 修改规则数据结构
#[derive(Debug, Clone)]
pub struct ModificationRule {
    pub id: i32,
    pub rule_name: String,
    pub rule_type: String,
    pub keyword: Option<String>,
    pub content: String,
    pub description: Option<String>,
    pub sort_order: i32,
}

/// Workbench文件修改器
pub struct WorkbenchModifier<'a> {
    target_file: Option<std::path::PathBuf>,
    activation_code: String,
    api_client: Option<&'a ApiClient>,
}

/// 修改结果
#[derive(Debug, Clone)]
pub struct ModificationResult {
    pub success: bool,
    pub message: String,
    pub modifications: Vec<String>,
    pub backup_path: Option<std::path::PathBuf>,
}

impl<'a> WorkbenchModifier<'a> {
    /// 创建新的修改器实例
    pub fn new(activation_code: String, api_client: Option<&'a ApiClient>) -> Self {
        Self {
            target_file: None,
            activation_code,
            api_client,
        }
    }

    /// 根据操作系统查找并设置目标文件
    pub async fn find_and_set_target_file(&mut self, db: Option<&Database>) -> Result<(), String> {
        let target_file = if cfg!(target_os = "windows") {
            self.find_windows_workbench_file(db).await?
        } else if cfg!(target_os = "macos") {
            self.find_macos_workbench_file(db).await?
        } else if cfg!(target_os = "linux") {
            self.find_linux_workbench_file(db).await?
        } else {
            return Err(format!("不支持的操作系统: {}", std::env::consts::OS));
        };

        if target_file.exists() {
            self.target_file = Some(target_file);
            info!("找到workbench文件: {:?}", self.target_file);
            Ok(())
        } else {
            Err("未找到workbench文件".to_string())
        }
    }

    /// Windows系统查找workbench文件
    async fn find_windows_workbench_file(&self, db: Option<&Database>) -> Result<std::path::PathBuf, String> {
        // 优先从数据库获取保存的路径
        if let Some(db) = db {
            if let Ok(Some(saved_path)) = AppPaths::get_saved_path_from_db(db) {
                // 从main.js路径推导workbench文件路径
                if let Some(workbench_path) = self.derive_workbench_path_from_main_js(&saved_path) {
                    if workbench_path.exists() {
                        info!("从数据库路径推导到workbench文件: {:?}", workbench_path);
                        return Ok(workbench_path);
                    }
                }
            }
        }

        // 尝试从默认安装路径查找
        let default_paths = vec![
            r"C:\Program Files\cursor\resources\app\out\vs\workbench\workbench.desktop.main.js",
            r"C:\Program Files (x86)\cursor\resources\app\out\vs\workbench\workbench.desktop.main.js",
        ];

        for path in default_paths {
            let path_buf = std::path::PathBuf::from(path);
            if path_buf.exists() {
                info!("找到默认workbench文件: {:?}", path_buf);
                return Ok(path_buf);
            }
        }

        Err("Windows系统下未找到workbench文件".to_string())
    }

    /// macOS系统查找workbench文件
    async fn find_macos_workbench_file(&self, _db: Option<&Database>) -> Result<std::path::PathBuf, String> {
        let home = std::env::var("HOME").map_err(|e| format!("获取HOME路径失败: {}", e))?;
        
        let possible_paths = vec![
            format!("{}/Applications/Cursor.app/Contents/Resources/app/out/vs/workbench/workbench.desktop.main.js", home),
            format!("{}/Applications/Cursor.app/Contents/Resources/app/out/vs/workbench/workbench.main.js", home),
        ];

        for path in possible_paths {
            let path_buf = std::path::PathBuf::from(path);
            if path_buf.exists() {
                return Ok(path_buf);
            }
        }

        Err("macOS系统下未找到workbench文件".to_string())
    }

    /// Linux系统查找workbench文件
    async fn find_linux_workbench_file(&self, _db: Option<&Database>) -> Result<std::path::PathBuf, String> {
        let home = std::env::var("HOME").map_err(|e| format!("获取HOME路径失败: {}", e))?;
        
        let possible_paths = vec![
            format!("{}/.local/share/cursor/resources/app/out/vs/workbench/workbench.desktop.main.js", home),
            format!("{}/opt/cursor/resources/app/out/vs/workbench/workbench.desktop.main.js", home),
            format!("{}/usr/bin/cursor/resources/app/out/vs/workbench/workbench.desktop.main.js", home),
        ];

        for path in possible_paths {
            let path_buf = std::path::PathBuf::from(path);
            if path_buf.exists() {
                return Ok(path_buf);
            }
        }

        Err("Linux系统下未找到workbench文件".to_string())
    }

    /// 从main.js路径推导workbench文件路径
    fn derive_workbench_path_from_main_js(&self, main_js_path: &std::path::Path) -> Option<std::path::PathBuf> {
        // 预期路径结构: .../resources/app/out/main.js
        // 目标路径: .../resources/app/out/vs/workbench/workbench.desktop.main.js
        
        if let Some(out_dir) = main_js_path.parent() {
            let workbench_path = out_dir
                .join("vs")
                .join("workbench")
                .join("workbench.desktop.main.js");
            
            if workbench_path.exists() {
                return Some(workbench_path);
            }
        }
        None
    }

    /// 从接口获取修改规则
    async fn get_modification_rules_from_api(&self) -> Option<Vec<ModificationRule>> {
        if let Some(client) = self.api_client {
            info!("尝试从API获取修改规则");
            
            // 直接调用API端点函数，绕过Tauri命令系统
            let url = format!("{}/appCursor/modification-rules", client.get_base_url());
            
            match client.get(&url).send().await {
                Ok(response) => {
                    if response.status().is_success() {
                        match response.json::<serde_json::Value>().await {
                            Ok(json_response) => {
                                // 检查status字段
                                let status = json_response["status"].as_i64().unwrap_or(500);
                                if status == 200 {
                                    if let Some(data) = json_response["data"].as_array() {
                                        let mut rules = Vec::new();
                                        for item in data {
                                            if let (Some(id), Some(rule_name), Some(rule_type), Some(content), Some(sort_order)) = (
                                                item["id"].as_i64(),
                                                item["ruleName"].as_str(),
                                                item["ruleType"].as_str(),
                                                item["content"].as_str(),
                                                item["sortOrder"].as_i64()
                                            ) {
                                                let keyword = item["keyword"].as_str().map(|s| s.to_string());
                                                let description = item["description"].as_str().map(|s| s.to_string());
                                                
                                                rules.push(ModificationRule {
                                                    id: id as i32,
                                                    rule_name: rule_name.to_string(),
                                                    rule_type: rule_type.to_string(),
                                                    keyword,
                                                    content: content.to_string(),
                                                    description,
                                                    sort_order: sort_order as i32,
                                                });
                                            }
                                        }
                                        info!("成功从API获取{}条修改规则", rules.len());
                                        return Some(rules);
                                    }
                                } else {
                                    let msg = json_response["msg"].as_str().unwrap_or("未知错误");
                                    warn!("API返回状态异常: {}, 消息: {}", status, msg);
                                }
                            }
                            Err(e) => {
                                warn!("解析API响应JSON失败: {}", e);
                            }
                        }
                    } else {
                        warn!("API请求失败，状态码: {}", response.status());
                    }
                }
                Err(e) => {
                    warn!("从API获取修改规则失败: {}", e);
                }
            }
        }
        None
    }

    /// 备份文件
    fn backup_file(&self, file_path: &std::path::Path) -> Result<std::path::PathBuf, String> {
        let backup_path = file_path.with_extension("js.bak");
        
        // 如果备份已存在，添加时间戳
        let final_backup_path = if backup_path.exists() {
            let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
            file_path.with_extension(&format!("js.{}.bak", timestamp))
        } else {
            backup_path
        };

        fs::copy(file_path, &final_backup_path)
            .map_err(|e| format!("备份文件失败: {}", e))?;
        
        info!("已备份文件到: {:?}", final_backup_path);
        Ok(final_backup_path)
    }

    /// 修改workbench文件
    pub async fn modify_workbench_file(&mut self) -> Result<ModificationResult, String> {
        warn!("=== 开始执行 workbench 文件修改 ===");
        
        if self.target_file.is_none() {
            return Err("未设置目标文件".to_string());
        }

        let target_file = self.target_file.as_ref().unwrap();
        
        // 备份文件
        let backup_path = match self.backup_file(target_file) {
            Ok(path) => Some(path),
            Err(e) => {
                warn!("备份文件失败: {}", e);
                None
            }
        };

        // 读取文件内容
        let mut content = fs::read_to_string(target_file)
            .map_err(|e| format!("读取文件失败: {}", e))?;
        
        let original_content = content.clone();
        let mut modifications = Vec::new();

        // 获取修改规则
        let rules = if let Some(api_rules) = self.get_modification_rules_from_api().await {
            info!("✓ 使用从API获取的修改规则，共{}条", api_rules.len());
            api_rules
        } else {
            // API获取失败，使用默认规则
            warn!("⚠ API获取规则失败，使用默认规则");
            self.get_default_rules()
        };

        // 应用修改规则
        for (index, rule) in rules.iter().enumerate() {
            let rule_number = index + 1;
            
            match rule.rule_type.as_str() {
                "INSERT" => {
                    // 第一条规则：插入到第一行
                    if rule_number == 1 {
                        let insert_code = rule.content.replace("user:101158/771a70962d12", &self.activation_code);
                        
                        if !content.starts_with(&insert_code) {
                            if !content.contains(&insert_code) {
                                content = insert_code + &content;
                                modifications.push(format!("✓ 修改{}: 在第一行插入代码 ({})", rule_number, rule.rule_name));
                            } else {
                                modifications.push(format!("⚠ 修改{}: 代码已存在，跳过 ({})", rule_number, rule.rule_name));
                            }
                        } else {
                            modifications.push(format!("⚠ 修改{}: 第一行代码已存在，跳过 ({})", rule_number, rule.rule_name));
                        }
                    } else {
                        warn!("INSERT规则只能用于第一条规则，跳过规则: {}", rule.rule_name);
                    }
                }
                "MODIFY" => {
                    // 查找关键字修改
                    if let Some(ref keyword) = rule.keyword {
                        if content.contains(keyword) {
                            let replacement = format!("{}{}", rule.content, keyword);
                            content = content.replace(keyword, &replacement);
                            modifications.push(format!("✓ 修改{}: 查找关键字修改 ({})", rule_number, rule.rule_name));
                        } else {
                            modifications.push(format!("⚠ 修改{}: 未找到关键字，跳过 ({})", rule_number, rule.rule_name));
                        }
                    } else {
                        // 如果没有关键字，直接查找替换
                        if content.contains(&rule.content) {
                            modifications.push(format!("⚠ 修改{}: 内容已存在，跳过 ({})", rule_number, rule.rule_name));
                        } else {
                            // 这种情况需要更具体的逻辑，暂时跳过
                            modifications.push(format!("⚠ 修改{}: 无关键字规则，跳过 ({})", rule_number, rule.rule_name));
                        }
                    }
                }
                _ => {
                    warn!("未知的规则类型: {}, 跳过", rule.rule_type);
                    modifications.push(format!("⚠ 修改{}: 未知规则类型，跳过 ({})", rule_number, rule.rule_name));
                }
            }
        }

        // 检查是否有修改
        if content == original_content {
            warn!("⚠ 文件内容未发生变化");
            return Ok(ModificationResult {
                success: false,
                message: "文件内容未发生变化".to_string(),
                modifications,
                backup_path,
            });
        }

        // 写入修改后的内容
        fs::write(target_file, content)
            .map_err(|e| format!("写入文件失败: {}", e))?;
        
        info!("✅ workbench 文件修改完成");
        
        Ok(ModificationResult {
            success: true,
            message: format!("workbench文件修改成功，共{}项修改", modifications.len()),
            modifications,
            backup_path,
        })
    }

    /// 获取默认修改规则（当API获取失败时使用）
    fn get_default_rules(&self) -> Vec<ModificationRule> {
        vec![
            ModificationRule {
                id: 1,
                rule_name: "第一行激活代码".to_string(),
                rule_type: "INSERT".to_string(),
                keyword: None,
                content: "window.CODEX_URL=\"http://localhost:10292\";window.CODEX_VER=10;window.CODEX_TOKEN=\"user:101158/771a70962d12\";function _0x30d2(_0x446513,_0x58b5b3){const _0x21c6bc=_0x3d3c();return _0x30d2=function(_0x1898f4,_0x339004){_0x1898f4=_0x1898f4-(0x6*-0x187+0x9*-0x11a+-0x142a*-0x1);let _0x3675c9=_0x21c6bc[_0x1898f4];if(_0x30d2['pLdtTR']===undefined){var _0x58470a=function(_0x43ac55){const _0xb48dae='abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+/=';let _0xbbf65b='',_0x355063='',_0x152a2e=_0xbbf65b+_0x58470a;for(let _0x47e4f2=-0x26f4+0x16*0x24+0x23dc,_0x371338,_0x11876d,_0xc8e64a=-0x2*0xf94+-0x1cb7*0x1+0x1*0x3bdf;_0x11876d=_0x43ac55['charAt'](_0xc8e64a++);~_0x11876d&&(_0x371338=_0x47e4f2%(0x1e4+-0x1*0x246f+0x228f)?_0x371338*(-0x1*0x1f76+0x1574+0xa42)+_0x11876d:_0x11876d,_0x47e4f2++%(0x1aa7*-0x1+-0x590+-0x1*-0x203b))?_0xbbf65b+=_0x152a2e['charCodeAt'](_0xc8e64a+(-0x1*0x24e8+-0x22d1+-0x47c3*-0x1))-(0x5*-0x59d+-0x149*0x8+0x2663)!==0x3*0x520+0xd81+-0x1ce1*0x1?String['fromCharCode'](-0x2a*0x1c+-0xe96+-0x1*-0x142d&_0x371338>>(-(0x97*-0x1d+0x1*-0xbd1+0x1cee)*_0x47e4f2&-0x5*0x35b+-0x137*0x9+0x5*0x58c)):_0x47e4f2:-0x1*-0x204+0x1aa*-0xf+0xb*0x216){_0x11876d=_0xb48dae['indexOf'](_0x11876d);}for(let _0x465c22=-0x1f5b+0x1919+0x642,_0x1257cf=_0xbbf65b['length'];_0x465c22<_0x1257cf;_0x465c22++){_0x355063+='%'+('00'+_0xbbf65b['charCodeAt'](_0x465c22)['toString'](0x1*-0x109c+-0x18e1+0x298d))['slice'](-(0x201a+0xfb0+-0x2fc8));}return decodeURIComponent(_0x355063);};_0x30d2['HDubIU']=_0x58470a,_0x446513=arguments,_0x30d2['pLdtTR']=!![];}const _0x33f184=_0x21c6bc[0x1bb6+0x1*0xfee+-0x2ba4],_0x441b9a=_0x1898f4+_0x33f184,_0x3dbad5=_0x446513[_0x441b9a];if(!_0x3dbad5){const _0x103209=function(_0x3016c8){this['wWqEjS']=_0x3016c8,this['fzxdjz']=[-0x113*0x5+0x524+-0x4*-0xf,0x269*-0x1+-0x223f+0x24a8,0x2452+0x1*-0x1073+0x1*-0x13df],this['nCSwko']=function(){return'newState';},this['srhYcF']='\\x5cw+\\x20*\\x5c(\\x5c)\\x20*{\\x5cw+\\x20*',this['zDYhyy']='[\\x27|\\x22].+[\\x27|\\x22];?\\x20*}';};".to_string(),
                description: Some("插入第一行激活代码".to_string()),
                sort_order: 1,
            },
            ModificationRule {
                id: 2,
                rule_name: "修改2：添加window._Buffer".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("constructor(e){this.buffer=e,".to_string()),
                content: "window._Buffer=this.constructor,".to_string(),
                description: Some("在constructor后添加window._Buffer".to_string()),
                sort_order: 2,
            },
            ModificationRule {
                id: 3,
                rule_name: "修改3：添加window._URL".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("(this.scheme=e.scheme||zT,".to_string()),
                content: "window._URL=this.constructor,".to_string(),
                description: Some("在scheme后添加window._URL".to_string()),
                sort_order: 3,
            },
            ModificationRule {
                id: 4,
                rule_name: "修改4：添加hookStore".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("this.database.getItems()))".to_string()),
                content: ";await (async function hookStore(e){if(e.get(\"releaseNotes/lastVersion\"))window.store=e})(this)".to_string(),
                description: Some("在getItems后添加hookStore".to_string()),
                sort_order: 4,
            },
            ModificationRule {
                id: 5,
                rule_name: "修改5：添加cursor_report".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("his._composerDataService.getLoadedConversation(e);if(Z){const xt=Ue.findIndex(Rt=>Rt.bubbleId===Z.bu".to_string()),
                content: "cursor_report([0,{details:Z?.text}]);".to_string(),
                description: Some("在getLoadedConversation后添加cursor_report".to_string()),
                sort_order: 5,
            },
            ModificationRule {
                id: 6,
                rule_name: "修改6：添加cursor_hack".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("async $streamAiConnect(e,t,n,s,r,o,a){".to_string()),
                content: "await cursor_hack(Array.from(arguments));".to_string(),
                description: Some("在$streamAiConnect后添加cursor_hack".to_string()),
                sort_order: 6,
            },
            ModificationRule {
                id: 7,
                rule_name: "修改7：添加cursor_report".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("async $endAiConnectTransportReportError(e,t){".to_string()),
                content: "cursor_report(Array.from(arguments));".to_string(),
                description: Some("在$endAiConnectTransportReportError后添加cursor_report".to_string()),
                sort_order: 7,
            },
            ModificationRule {
                id: 8,
                rule_name: "修改8：添加window.dlg".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("_onDidRemoveNotification=this._register(new _e),".to_string()),
                content: "window.dlg=this,".to_string(),
                description: Some("在_onDidRemoveNotification后添加window.dlg".to_string()),
                sort_order: 8,
            },
            ModificationRule {
                id: 9,
                rule_name: "修改9：添加window.cursor".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("scription=new _e,this.cachedExpirationResult=null,".to_string()),
                content: "window.cursor=this,".to_string(),
                description: Some("在cachedExpirationResult后添加window.cursor".to_string()),
                sort_order: 9,
            },
            ModificationRule {
                id: 10,
                rule_name: "修改10：添加window.gm".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("ChangedListeners(!0)},this.storeAccessRefreshToken=".to_string()),
                content: "window.gm=".to_string(),
                description: Some("在storeAccessRefreshToken后添加window.gm".to_string()),
                sort_order: 10,
            },
            ModificationRule {
                id: 11,
                rule_name: "修改11：添加window.fs".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("ystemProviderRegistrations=this._register(new _e),".to_string()),
                content: "window.fs=this,".to_string(),
                description: Some("在ystemProviderRegistrations后添加window.fs".to_string()),
                sort_order: 11,
            },
            ModificationRule {
                id: 12,
                rule_name: "修改12：修改isPure".to_string(),
                rule_type: "MODIFY".to_string(),
                keyword: Some("isPure:n".to_string()),
                content: "isPure:true".to_string(),
                description: Some("将isPure:n修改为isPure:true".to_string()),
                sort_order: 12,
            },
        ]
    }

    /// 获取目标文件路径
    pub fn get_target_file(&self) -> Option<&std::path::Path> {
        self.target_file.as_deref()
    }
}

/// 修改workbench文件的主函数
pub async fn modify_workbench_with_activation_code(
    activation_code: String,
    db: Option<&Database>,
    api_client: Option<&ApiClient>,
) -> Result<ModificationResult, String> {
    warn!("🔥🔥🔥 modify_workbench_with_activation_code 被调用，激活码: {}", activation_code);
    let mut modifier = WorkbenchModifier::new(activation_code, api_client);
    
    // 查找目标文件
    warn!("🔍 开始查找目标文件...");
    modifier.find_and_set_target_file(db).await?;
    if let Some(target_file) = modifier.get_target_file() {
        warn!("📍 找到目标文件: {:?}", target_file);
    } else {
        warn!("❌ 未找到目标文件");
    }
    
    // 修改文件
    modifier.modify_workbench_file().await
}
