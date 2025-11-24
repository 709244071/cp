// proxy.js（带日志的版本）
const http = require('http');
const url = require('url');

const server = http.createServer((req, res) => {
   
    // 设置CORS头
    res.setHeader('Access-Control-Allow-Origin', '*');
    res.setHeader('Access-Control-Allow-Methods', '*');
    res.setHeader('Access-Control-Allow-Headers', '*');

    if (req.method === 'OPTIONS') {
        console.log("处理OPTIONS预请求");
        res.writeHead(200);
        res.end();
        return;
    }

    // 拼接目标URL（直接转发到jbemail.asia）
    const targetUrl = `http://jbemail.asia${req.url}`;
    console.log("转发到：", targetUrl);

    const targetObj = new URL(targetUrl);
    const proxyReq = http.request({
        hostname: targetObj.hostname,
        port: targetObj.port || 80,
        path: targetObj.pathname + targetObj.search,
        method: req.method,
        headers: {
            // 转发关键头信息
            'User-Agent': req.headers['user-agent'],
            'Accept': req.headers['accept'],
            'Referer': req.headers['referer'] || 'http://jbemail.asia/'
        }
    }, (proxyRes) => {
        console.log("目标服务器响应状态：", proxyRes.statusCode);
        res.writeHead(proxyRes.statusCode, proxyRes.headers);
        proxyRes.pipe(res, { end: true });
    });

    proxyReq.on('error', (err) => {
        console.error("转发错误：", err);
        res.writeHead(500);
        res.end("代理转发失败：" + err.message);
    });

    req.pipe(proxyReq, { end: true });
});

server.listen(3000, '0.0.0.0', () => { // 监听所有网卡，确保外部可访问
    console.log('代理服务器运行在 http://0.0.0.0:3000');
});