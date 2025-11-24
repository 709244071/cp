// Cursor Token 自动替换注入代码
// 在 main.js 中注入此代码，实现无感 token 切换

(function() {
    const fs = require("fs");
    const path = require("path");
    const os = require("os");
    
    // Token 缓存（避免频繁读文件）
    let cachedToken = null;
    let lastReadTime = 0;
    const CACHE_TTL = 5000; // 5秒缓存时间
    
    // 读取 token（带缓存）
    function getToken() {
        const now = Date.now();
        
        // 如果缓存有效，直接返回
        if (cachedToken && (now - lastReadTime) < CACHE_TTL) {
            return cachedToken;
        }
        
        try {
            const tokenPath = path.join(os.homedir(), ".cursor_info");
            const token = fs.readFileSync(tokenPath, "utf8").trim();
            
            if (token) {
                cachedToken = token;
                lastReadTime = now;
                return token;
            }
        } catch (err) {
            // 读取失败，使用缓存的 token（如果有）
            if (cachedToken) {
                return cachedToken;
            }
        }
        
        return null;
    }
    
    // 拦截 fetch 请求
    const originalFetch = global.fetch || window.fetch;
    const patchedFetch = function(url, options = {}) {
        // 检查是否是 Cursor API 请求
        if (typeof url === 'string' && 
            (url.includes('cursor.sh') || url.includes('cursor.com'))) {
            
            const token = getToken();
            if (token) {
                // 确保 options.headers 存在
                options.headers = options.headers || {};
                
                // 替换 Authorization header
                if (options.headers instanceof Headers) {
                    options.headers.set('Authorization', `Bearer ${token}`);
                } else {
                    options.headers['Authorization'] = `Bearer ${token}`;
                }
                
                console.log('[Token Injector] Token replaced for:', url);
            }
        }
        
        return originalFetch.call(this, url, options);
    };
    
    // 替换全局 fetch
    if (global.fetch) global.fetch = patchedFetch;
    if (window.fetch) window.fetch = patchedFetch;
    
    // 拦截 XMLHttpRequest（如果 Cursor 使用 XHR）
    const originalOpen = XMLHttpRequest.prototype.open;
    const originalSetRequestHeader = XMLHttpRequest.prototype.setRequestHeader;
    
    XMLHttpRequest.prototype.open = function(method, url, ...args) {
        this._url = url;
        return originalOpen.apply(this, [method, url, ...args]);
    };
    
    XMLHttpRequest.prototype.setRequestHeader = function(header, value) {
        // 如果是 Authorization header 且是 Cursor API 请求
        if (header.toLowerCase() === 'authorization' && 
            this._url && 
            (this._url.includes('cursor.sh') || this._url.includes('cursor.com'))) {
            
            const token = getToken();
            if (token) {
                console.log('[Token Injector] XHR Token replaced for:', this._url);
                return originalSetRequestHeader.call(this, header, `Bearer ${token}`);
            }
        }
        
        return originalSetRequestHeader.call(this, header, value);
    };
    
    console.log('[Token Injector] Cursor token auto-replace is active');
})();

