import { invoke } from '@tauri-apps/api/core'
import type {
  ApiResponse,
  LoginResponse,
  UserInfo,
  AccountPoolInfo,
  CursorUsagePercentage,
  CursorBasicUsage,
  PublicInfo,
  MachineInfo,
  HistoryRecord,
  HistoryAccountRecord,
  Article,
  CheckUserResponse,
  RegisterResponse,
} from './types'
import Logger from '../utils/logger'
import { apiClient } from '@/utils/apiClient'

// 错误处理
function handleApiResponse<T>(response: ApiResponse<T>): T {
  // 兼容字符串和数字类型的 status
  const status = typeof response.status === 'string' ? parseInt(response.status, 10) : response.status
  
  if (status === 200) {
    // 成功时返回 data
    if (response.data) {
      return response.data
    }
    // 如果没有data，返回空对象
    return {} as T
  }

  // 状态码不为200时抛出错误，优先使用服务器返回的消息
  throw new ApiError(response.msg || '链接服务器失败，请稍后再试')
}

// API 错误类
export class ApiError extends Error {
  public statusCode?: number

  constructor(message: string, statusCode?: number) {
    super(message)
    this.name = 'ApiError'
    this.statusCode = statusCode
  }
}

// 用户认证相关 API

/**
 * 检查用户登录状态
 * @param email 用户邮箱
 * @returns 用户登录状态信息
 */
export async function checkUser(email?: string): Promise<CheckUserResponse> {
  try {
    const response = await apiClient.request<ApiResponse<CheckUserResponse>>('check_user', {
      email: email || '',
    })
    // 直接返回原始响应中的字段，而不是通过handleApiResponse处理
    // 兼容字符串和数字类型的 status
    const status = typeof response.status === 'string' ? parseInt(response.status, 10) : response.status
    if (status === 200) {
      return {
        status: status,
        msg: response.msg,
        isLoggedIn: response.data?.isLoggedIn || false,
        userInfo: response.data?.userInfo,
      }
    }
    return handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '无法验证用户状态')
  }
}

export async function sendCode(email: string, purpose: string): Promise<void> {
  try {
    const response = await apiClient.request<ApiResponse<void>>('send_code', {
      email,
      type: purpose,
    })
    return handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '发送验证码失败')
  }
}

export async function register(
  email: string,
  code: string,
  password: string,
  spread: string,
): Promise<RegisterResponse> {
  try {
    const response = await apiClient.request<ApiResponse<RegisterResponse>>('register', {
      email,
      code,
      password,
      spread,
    })
    return handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '注册失败')
  }
}

export async function login(
  account: string,
  password: string,
  spread: string,
): Promise<LoginResponse> {
  try {
    const response = await apiClient.request<ApiResponse<LoginResponse>>('login', {
      account,
      password,
      spread,
    })
    return handleApiResponse(response)
  } catch (error) {
    await Logger.error('登录失败', { file: 'api/index.ts' })
    throw new ApiError(error instanceof Error ? error.message : '登录失败')
  }
}

// 用户信息相关 API
export async function getUserInfo(): Promise<UserInfo> {
  try {
    const response = await apiClient.request<ApiResponse<UserInfo>>('get_user_info')
    return handleApiResponse(response)
  } catch (error) {
    if (error instanceof ApiError) {
      throw error
    }
    throw new ApiError(error instanceof Error ? error.message : '链接服务器失败')
  }
}

export async function getAccount(account?: string, usageCount?: string): Promise<AccountPoolInfo> {
  try {
    const response = await apiClient.request<ApiResponse<AccountPoolInfo>>('get_account', {
      account,
      usageCount,
    })
    return handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '获取账户信息失败')
  }
}

// Cursor 平台相关 API
export async function getUsage(token: string): Promise<CursorUsagePercentage> {
  try {
    const response = await invoke<ApiResponse<CursorUsagePercentage>>('get_usage', {
      token,
    })
    
    // 检查响应状态，兼容字符串和数字类型的 status
    const status = typeof response.status === 'string' ? parseInt(response.status, 10) : response.status
    if (status === 200 && response.data) {
      return response.data
    }
    
    // 如果状态不是200或者没有data，抛出错误
    const errorMsg = response.msg || '获取Cursor使用量失败'
    throw new ApiError(errorMsg)
  } catch (error) {
    const errorMsg = error instanceof Error ? error.message : String(error)

    if (errorMsg === 'cursor_db_error') {
      throw new ApiError('cursor_db_error')
    } else if (errorMsg === 'cursor_network_error') {
      throw new ApiError('cursor_network_error')
    } else if (errorMsg === 'cursor_data_error') {
      throw new ApiError('cursor_data_error')
    } else {
      // 如果是ApiError，直接重新抛出
      if (error instanceof ApiError) {
        throw error
      }
      throw new ApiError('cursor_unknown_error')
    }
  }
}

export async function getCursorBasicUsage(): Promise<CursorBasicUsage> {
  try {
    Logger.info('API: 调用 getCursorBasicUsage')
    const response = await invoke<ApiResponse<CursorBasicUsage>>('get_cursor_basic_usage')
    Logger.info(`API: getCursorBasicUsage response: ${JSON.stringify(response)}`)

    const status = typeof response.status === 'string' ? parseInt(response.status, 10) : response.status
    if (status === 200 && response.data) {
      Logger.info(`API: 返回 data: ${JSON.stringify(response.data)}`)
      return response.data
    }

    const errorMsg = response.msg || '获取Cursor普通模型额度失败'
    throw new ApiError(errorMsg)
  } catch (error) {
    Logger.error(`API: getCursorBasicUsage error: ${error}`)
    if (error instanceof ApiError)
      throw error
    throw new ApiError(error instanceof Error ? error.message : '获取Cursor普通模型额度失败')
  }
}

// 系统信息相关 API
export async function getPublicInfo(): Promise<PublicInfo> {
  try {
    const response = await apiClient.request<ApiResponse<PublicInfo>>('get_public_info')
    return handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '获取公共信息失败')
  }
}

export async function refreshInbound(): Promise<boolean> {
  try {
    return await invoke<boolean>('refresh_inbound')
  } catch (error) {
    await Logger.error('刷新线路失败', { file: 'api/index.ts' })
    throw new ApiError(error instanceof Error ? error.message : '刷新线路失败')
  }
}

// 账户管理相关 API
export async function activate(code: string): Promise<void> {
  try {
    // 获取设备标识符（使用机器码）
    let deviceNo: string | undefined
    try {
      await Logger.info('🔍 开始获取机器码信息...')
      const machineInfo = await getMachineIds()
      await Logger.info(`📦 getMachineIds 返回: ${JSON.stringify(machineInfo)}`)
      
      // 使用 machineId 字段（Rust 后端返回的字段）
      const machineIdentifier = machineInfo.machineId
      if (machineIdentifier && machineIdentifier.trim().length > 0) {
        deviceNo = `MACHINE-${machineIdentifier}`
        await Logger.info(`✅ 成功获取设备标识: ${deviceNo}`)
      } else {
        // 如果 Cursor 未运行或数据库不存在，machineId 可能为空
        // 生成一个基于浏览器/系统的唯一标识作为备用
        const fallbackId = await generateFallbackDeviceId()
        deviceNo = `FALLBACK-${fallbackId}`
        await Logger.warn(`⚠️ Cursor machineId 为空，使用备用设备标识: ${deviceNo}`)
      }
    } catch (error) {
      await Logger.error(`❌ 获取设备标识失败: ${error}`)
      // 即使出错也尝试生成备用ID
      const fallbackId = await generateFallbackDeviceId()
      deviceNo = `FALLBACK-${fallbackId}`
      await Logger.info(`🔄 使用备用设备标识: ${deviceNo}`)
    }

    await Logger.info(`📤 准备调用 activate 命令: code=${code.substring(0, 8)}..., deviceNo=${deviceNo}`)
    
    // 直接调用 Tauri 命令，不通过 apiClient
    // 注意：Tauri 参数使用 camelCase，Rust 端会自动转换为 snake_case
    const response = await invoke<ApiResponse<void>>('activate', {
      code,
      deviceNo,
    })
    
    await Logger.info(`📥 activate 命令返回: ${JSON.stringify(response)}`)
    handleApiResponse(response)
  } catch (error) {
    await Logger.error(`❌ activate 调用失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '激活失败')
  }
}

/**
 * 生成备用设备标识符（当 Cursor machineId 不可用时）
 * 使用多个浏览器/系统特征组合生成唯一标识
 */
async function generateFallbackDeviceId(): Promise<string> {
  try {
    // 收集系统特征
    const features = [
      navigator.userAgent,
      navigator.language,
      navigator.hardwareConcurrency?.toString() || '',
      screen.width + 'x' + screen.height,
      screen.colorDepth?.toString() || '',
      new Date().getTimezoneOffset().toString(),
      navigator.platform,
    ]

    // 生成简单哈希
    const combined = features.join('|')
    let hash = 0
    for (let i = 0; i < combined.length; i++) {
      const char = combined.charCodeAt(i)
      hash = (hash << 5) - hash + char
      hash = hash & hash // Convert to 32-bit integer
    }

    // 转为正数并格式化
    const uniqueId = Math.abs(hash).toString(36).toUpperCase()
    
    // 尝试从 localStorage 获取或保存持久化 ID
    const storageKey = 'device_fallback_id'
    try {
      const storedId = localStorage.getItem(storageKey)
      if (storedId) {
        await Logger.info(`📂 使用已保存的备用设备ID: ${storedId}`)
        return storedId
      }
      localStorage.setItem(storageKey, uniqueId)
      await Logger.info(`💾 保存备用设备ID: ${uniqueId}`)
    } catch (storageError) {
      await Logger.warn(`⚠️ localStorage 不可用: ${storageError}`)
    }

    return uniqueId
  } catch (error) {
    await Logger.error(`生成备用设备ID失败: ${error}`)
    // 最后的兜底：使用时间戳
    return Date.now().toString(36).toUpperCase()
  }
}

export async function changePassword(oldPassword: string, newPassword: string): Promise<void> {
  try {
    const response = await apiClient.request<ApiResponse<void>>('change_password', {
      oldPassword,
      newPassword,
    })
    handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '修改密码失败')
  }
}

// 机器码和账户切换相关 API
export async function resetMachineId(
  params: {
    forceKill?: boolean
    machineId?: string
  } = {},
): Promise<boolean> {
  try {
    return await invoke<boolean>('reset_machine_id', {
      forceKill: params.forceKill || false,
      machineId: params.machineId,
    })
  } catch (error) {
    await Logger.error('重置机器码失败', { file: 'api/index.ts' })
    throw new ApiError(error instanceof Error ? error.message : '重置机器码失败')
  }
}

export async function switchAccount(
  email: string,
  token: string,
  forceKill: boolean = false,
): Promise<void> {
  try {
    const result = await invoke<boolean>('switch_account', {
      email,
      token,
      forceKill,
    })
    if (result !== true) {
      await Logger.error(`切换账户失败: ${email}`, { file: 'api/index.ts' })
      throw new Error('切换账户失败')
    }
  } catch (error) {
    await Logger.error(`切换账户失败: ${email}, ${error}`, {
      file: 'api/index.ts',
    })
    const errorMsg = error instanceof Error ? error.message : '切换账户失败'
    if (errorMsg.includes('Cursor进程正在运行')) {
      throw new Error('请先关闭 Cursor 或选择强制终止进程')
    }
    throw error
  }
}

export async function getMachineIds(): Promise<MachineInfo> {
  try {
    return await invoke<MachineInfo>('get_machine_ids')
  } catch (error) {
    await Logger.error('获取机器码失败', { file: 'api/index.ts' })
    throw new ApiError(error instanceof Error ? error.message : '获取机器码失败')
  }
}

export async function checkCursorRunning(): Promise<boolean> {
  try {
    return await invoke<boolean>('check_cursor_running')
  } catch (error) {
    await Logger.error('检查Cursor状态失败', { file: 'api/index.ts' })
    throw new ApiError(error instanceof Error ? error.message : '检查Cursor状态失败')
  }
}

// 管理员权限相关 API
export async function checkAdminPrivileges(): Promise<boolean> {
  try {
    return await invoke<boolean>('check_admin_privileges')
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '检查管理员权限失败')
  }
}

// Hook 相关 API
export async function checkHookStatus(): Promise<boolean> {
  try {
    return await invoke<boolean>('is_hook', {})
  } catch (error) {
    Logger.error(`检查hook状态错误: ${error}`)

    const errorMsg = error instanceof Error ? error.message : String(error)
    if (
      errorMsg.includes('MAIN_JS_NOT_FOUND') ||
      errorMsg.includes('创建应用路径失败') ||
      errorMsg.includes('main.js 路径不存在')
    ) {
      Logger.warn('找不到main.js，默认返回hook状态为false')
      return false
    }

    throw error
  }
}

export async function applyHook(forceKill: boolean = false): Promise<void> {
  try {
    await invoke<void>('hook_main_js', {
      forceKill,
    })
  } catch (error) {
    const errorMsg = error instanceof Error ? error.message : String(error)
    await Logger.error(`应用hook失败: ${errorMsg}`, { file: 'api/index.ts' })

    if (errorMsg.includes('Cursor进程正在运行')) {
      throw new Error('请先关闭 Cursor 或选择强制终止进程')
    }

    throw error
  }
}

export async function findCursorPath(selectedPath: string): Promise<boolean> {
  try {
    return await invoke<boolean>('find_cursor_path', { selectedPath })
  } catch (error) {
    Logger.error(`查找Cursor路径错误: ${error}`)
    throw error
  }
}

export async function restoreHook(forceKill: boolean = false): Promise<void> {
  try {
    await invoke<void>('restore_hook', {
      forceKill,
    })
  } catch (error) {
    const errorMsg = error instanceof Error ? error.message : String(error)
    await Logger.error(`恢复hook失败: ${errorMsg}`, { file: 'api/index.ts' })

    if (errorMsg.includes('Cursor进程正在运行')) {
      throw new Error('请先关闭 Cursor 或选择强制终止进程')
    }

    throw error
  }
}

export async function resetPassword(email: string, code: string, password: string): Promise<void> {
  try {
    const response = await apiClient.request<ApiResponse<void>>('reset_password', {
      email,
      code,
      password,
    })
    return handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '重置密码失败')
  }
}

// 添加关闭和启动Cursor的API
export async function closeCursor(): Promise<boolean> {
  return await invoke('close_cursor')
}

export async function launchCursor(): Promise<boolean> {
  return await invoke('launch_cursor')
}

// 登出
export async function logout(): Promise<void> {
  try {
    const response = await apiClient.request<ApiResponse<void>>('logout')
    return handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '登出失败')
  }
}

// 使用键值存储实现历史记录功能

/**
 * 保存历史记录
 * @param record 历史记录
 */
export async function saveHistoryRecord(record: HistoryRecord): Promise<void> {
  try {
    const records = await getHistoryRecords()

    records.push(record)

    await setUserData('user.history', JSON.stringify(records))
  } catch (error) {
    Logger.error(`保存历史记录失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '保存历史记录失败')
  }
}

/**
 * 批量保存历史记录
 * @param records 历史记录数组
 */
export async function saveHistoryRecords(records: HistoryRecord[]): Promise<void> {
  try {
    let existingRecords = await getHistoryRecords()

    existingRecords = [...existingRecords, ...records]

    await setUserData('user.history', JSON.stringify(existingRecords))
  } catch (error) {
    Logger.error(`批量保存历史记录失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '保存历史记录失败')
  }
}

/**
 * 获取所有历史记录
 * @returns 历史记录数组
 */
export async function getHistoryRecords(): Promise<HistoryRecord[]> {
  try {
    const data = await getUserData('user.history')
    if (!data) {
      return []
    }

    try {
      return JSON.parse(data) as HistoryRecord[]
    } catch (e) {
      Logger.error(`历史记录解析失败: ${e}`)
      return []
    }
  } catch (error) {
    Logger.error(`获取历史记录失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '获取历史记录失败')
  }
}

/**
 * 清除所有历史记录
 */
export async function clearHistoryRecords(): Promise<void> {
  try {
    await delUserData('user.history')
  } catch (error) {
    Logger.error(`清除历史记录失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '清除历史记录失败')
  }
}

/**
 * 获取历史账户列表
 */
export async function getHistoryAccounts(): Promise<HistoryAccountRecord[]> {
  try {
    const data = await getUserData('user.history.accounts')
    if (!data) {
      return []
    }

    try {
      return JSON.parse(data) as HistoryAccountRecord[]
    } catch (e) {
      Logger.error(`历史账户解析失败: ${e}`)
      return []
    }
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '获取历史账户失败')
  }
}

/**
 * 删除历史账户
 * @param email 要删除的账户邮箱
 */
export async function removeHistoryAccount(email: string): Promise<void> {
  try {
    let accounts = await getHistoryAccounts()

    accounts = accounts.filter((a) => a.email !== email)

    await setUserData('user.history.accounts', JSON.stringify(accounts))
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '删除历史账户失败')
  }
}

/**
 * 清除所有历史账户
 */
export async function clearHistoryAccounts(): Promise<void> {
  try {
    await delUserData('user.history.accounts')
  } catch (error) {
    Logger.error(`清除历史账户失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '清除历史账户失败')
  }
}

/**
 * 保存用户API Token
 * @param token API Token
 */
export async function saveUserApiToken(token: string): Promise<void> {
  try {
    await setUserData('user.info.token', token)
  } catch (error) {
    Logger.error(`保存API Token失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '保存API Token失败')
  }
}

/**
 * 获取用户API Token
 * @returns API Token，如果不存在则返回null
 */
export async function getUserApiToken(): Promise<string | null> {
  try {
    return await getUserData('user.info.token')
  } catch (error) {
    Logger.error(`获取API Token失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '获取API Token失败')
  }
}

/**
 * 清除用户API Token
 */
export async function clearUserApiToken(): Promise<void> {
  try {
    await delUserData('user.info.token')
  } catch (error) {
    Logger.error(`清除API Token失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '清除API Token失败')
  }
}

// 添加通用的键值存储 API 方法

/**
 * 设置用户数据
 * @param key 键名
 * @param value 值
 */
export async function setUserData(key: string, value: string): Promise<void> {
  try {
    await invoke<ApiResponse<any>>('set_user_data', { key, value })
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '设置用户数据失败')
  }
}

/**
 * 获取用户数据
 * @param key 键名
 * @returns 获取的值，如果不存在则返回 null
 */
export async function getUserData(key: string): Promise<string | null> {
  try {
    const response = await invoke<
      ApiResponse<{
        value: string | null
      }>
    >('get_user_data', { key })
    const result = handleApiResponse(response)
    return result.value
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '获取用户数据失败')
  }
}

/**
 * 删除用户数据
 * @param key 键名
 */
export async function delUserData(key: string): Promise<void> {
  try {
    await invoke<ApiResponse<any>>('del_user_data', { key })
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '删除用户数据失败')
  }
}

// 使用通用 API 实现的特定功能

/**
 * 检查用户是否已接受免责声明
 * @returns 是否已接受
 */
export async function checkDisclaimerAccepted(): Promise<boolean> {
  try {
    const value = await getUserData('user.disclaimer.accepted')
    return value === 'true'
  } catch (error) {
    Logger.error(`检查免责声明失败: ${error}`)
    return false
  }
}

/**
 * 设置用户已接受免责声明
 */
export async function setDisclaimerAccepted(): Promise<void> {
  try {
    await setUserData('user.disclaimer.accepted', 'true')
  } catch (error) {
    Logger.error(`设置免责声明状态失败: ${error}`)
    throw error
  }
}

/**
 * 清除用户的免责声明接受状态
 */
export async function clearDisclaimerAccepted(): Promise<void> {
  try {
    await delUserData('user.disclaimer.accepted')
  } catch (error) {
    Logger.error(`清除免责声明状态失败: ${error}`)
    throw error
  }
}

// 获取公告列表
export async function getArticleList(): Promise<Article[]> {
  try {
    const response = await apiClient.request<ApiResponse<Article[]>>('get_article_list')
    return handleApiResponse(response)
  } catch (error) {
    Logger.error(`获取公告列表失败: ${error}`)
    return []
  }
}

// 检查文章是否已读
export async function isArticleRead(articleId: number): Promise<boolean> {
  try {
    const valueStr = await getUserData('system.articles')
    if (!valueStr) return false

    try {
      const readIds = JSON.parse(valueStr) as number[]

      if (Array.isArray(readIds)) {
        const result = readIds.includes(articleId)
        return result
      } else {
        Logger.error('已读文章ID不是一个数组:', readIds)
        return false
      }
    } catch (parseError) {
      Logger.error(`解析已读文章ID失败: ${parseError}, 原始数据: ${valueStr}`)
      return false
    }
  } catch (error) {
    Logger.error(`获取已读文章状态失败: ${error}`)
    return false
  }
}

// 标记文章为已读
export async function markArticleRead(articleId: number): Promise<void> {
  try {
    const response = await apiClient.request<ApiResponse<void>>('mark_article_read', { articleId })
    handleApiResponse(response)
  } catch (error) {
    throw new ApiError(error instanceof Error ? error.message : '标记文章已读失败')
  }
}

/**
 * 打开开发者工具
 */
export const openDevTools = () => {
  return invoke('open_devtools')
}

// 获取正在运行的Cursor路径
export async function getRunningCursorPath(): Promise<string> {
  try {
    return await invoke<string>('get_running_cursor_path')
  } catch (error) {
    Logger.error(`获取正在运行的Cursor路径失败: ${error}`)
    throw new ApiError(
      error instanceof Error ? error.message : '当前没有正在运行的Cursor, 请打开Cursor',
    )
  }
}

// 获取第一行激活代码
export async function getFirstLineCode(): Promise<{ code: string; version: string; timestamp: number }> {
  try {
    const response = await invoke<ApiResponse<{ code: string; version: string; timestamp: number }>>('get_first_line_code')
    return handleApiResponse(response)
  } catch (error) {
    Logger.error(`获取第一行激活代码失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '获取第一行激活代码失败')
  }
}

// 获取所有修改规则
export async function getModificationRules(): Promise<Array<{
  id: number;
  ruleName: string;
  ruleType: string;
  keyword: string | null;
  content: string;
  description: string | null;
  sortOrder: number;
}>> {
  try {
    const response = await invoke<ApiResponse<Array<{
      id: number;
      ruleName: string;
      ruleType: string;
      keyword: string | null;
      content: string;
      description: string | null;
      sortOrder: number;
    }>>>('get_modification_rules')
    return handleApiResponse(response)
  } catch (error) {
    Logger.error(`获取修改规则失败: ${error}`)
    throw new ApiError(error instanceof Error ? error.message : '获取修改规则失败')
  }
}
