# SDM Bridge

Manifest V3 扩展，只做一件事：把浏览器下载**静默**交给
[SDM Download Manager](https://github.com/xiaonaya/Shizuna-SDM/blob/main/DESIGN.md)。

它不下载文件、不拦截请求、不注入页面、不弹窗。

## 加载

1. 先启动 SDM，在“设置 → 桥接”中复制端口与 Secret。
2. 打开 Edge：`edge://extensions` → 打开“开发人员模式” → “加载解压缩的扩展” → 选择本目录。
3. 点击扩展图标打开设置（或“扩展选项”）：
   - 端口：与 SDM 显示一致（默认 7845）
   - Secret：粘贴 SDM 中的 64 位十六进制
   - 打开“启用接管”
   - 需要登录的下载：打开“携带 Cookie”，并在浏览器弹窗中授权站点访问
4. 点击“测试连接”，看到“已连接 · 密钥有效”。

## 行为

- 监听 `chrome.downloads.onCreated`，仅处理 `http(s)` 下载。
- 立即 `cancel` + `erase` 浏览器下载，随后 `POST /v1/enqueue`。
- 桌面端不可达、Secret 错误、端口错误或请求超时 → 自动
  `chrome.downloads.download()` 恢复浏览器下载，文件不会丢；badge 短暂显示 `!`。
- 健康检查失败不会弹窗、不会阻塞页面。
- 停用接管时不会碰任何下载，badge 为空。

## 权限说明

| 权限 | 用途 |
|---|---|
| `downloads` | 取消并恢复浏览器下载 |
| `cookies` | 仅在开启“携带 Cookie”并授权站点访问后读取当前 URL 的 Cookie |
| `storage` | 保存端口 / Secret / 开关 |
| `host_permissions: http://127.0.0.1/*` | 只与本地 SDM 通信 |
| `optional_host_permissions: *://*/*` | 可选；由用户显式授权以读取站点 Cookie，扩展本身不发起任何外网请求 |

所有数据只在本机扩展与 `127.0.0.1:<port>` 之间传输。
