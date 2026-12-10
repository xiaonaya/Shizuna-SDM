# Shizuna Download Manager

> 一个用 Rust + Tauri 2 + React 写的多线程下载器，长得好看，跑得安静喵。

## 中文介绍

Shizuna Download Manager（简称 SDM）是给自己日常用的下载器，目标很朴素：**比浏览器自带下载快、比老牌下载器好看、不弹广告**喵。

文件会被切成多段并行拉取，支持断点续传和镜像回退；界面走 Material 3，四套主题、氛围光、圆角弧度都能在设置里调。新增下载是独立的无边框弹窗：点开始后确认页渐隐，文件名和图标滑到进度页对应的位置；下完后同一块地方变成完成面板，可以直接打开、打开所在文件夹、复制链接或路径喵。

### v0.9 有什么

- **多线程分段下载**：默认 8 线程，1–32 可调，Range 探测 + 每个分片独立进度喵
- **断点续传 / 崩溃恢复**：分段状态落盘，重启后接着下喵
- **镜像回退**：主源失败自动换备用镜像，可开镜像严格校验喵
- **独立下载弹窗**：确认页 → 进度页同窗转场，完成页带五种后续操作喵
- **细节看得见**：速度、剩余时间、连接数、分片数、逐线程进度条喵
- **浏览器接管**：Edge 扩展把下载交给 SDM，扩展设置页跟随软件主题喵
- **系统集成**：托盘常驻、开机自启、完成通知、失败提示、剪贴板链接识别喵
- **界面**：子夜青 / 清晨青 / 极夜星火 / 长昼蓝四主题，氛围光，大圆角可减弱，低配自动降级喵
- **更新检查**：内置 GitHub Releases 检查，稳定版 / 预览版双渠道喵

### 技术栈

| 层 | 用的什么 |
| --- | --- |
| 内核 | Rust（tokio + reqwest，分段调度、断点续传、镜像回退） |
| 外壳 | Tauri 2（无边框窗口、托盘、单实例、深链） |
| 前端 | React + TypeScript + Vite + framer-motion |
| 样式 | 自建 Material 3 令牌（CSS 变量 + 主题切换） |
| 扩展 | Edge / Chromium MV3 |

### 自己编译

```bash
npm install
npm run tauri -- dev      # 开发模式，改前端热重载
npm run tauri -- build    # 打安装包
```

需要 Node 20+、Rust stable、WebView2 运行时（Win10/11 自带）喵。

### 数据放在哪

设置、任务历史、分段状态都在 `%APPDATA%\dev.shizuna.sdm\`：

- `settings.json`：所有设置（含更新渠道、上次看过的版本）
- `tasks.json`：任务列表与历史

升级安装**不会**动这个目录，所以换版本之后设置和下载历史都还在喵。

### 参与开发

欢迎各位开发者一起来玩喵！遇到 Bug、有问题、想要新功能，欢迎直接提交 Issue；想改代码也欢迎提 PR，动手前先开个 Issue 聊聊想改什么，免得白写一场喵。

---

## English

> A multi-threaded download manager built with Rust + Tauri 2 + React. Pleasant to look at, quiet in the background.

Shizuna Download Manager (SDM) is a downloader I built for daily use. The goal was simple: **faster than the browser's built-in downloader, better looking than the old classics, and absolutely no ads.**

Files are split into segments fetched in parallel, with resume support and mirror fallback. The UI follows Material 3 with four themes, ambient glow and adjustable corner radius. Adding a download opens its own frameless window: press start, the confirmation page fades out, the filename and icon glide into their slots on the progress page, and when it finishes the same panel turns into a completion view with open / open folder / copy link / copy path.

### What's in v0.9

- **Segmented multi-thread download** — 8 threads by default, 1–32 configurable, Range probing with per-segment progress
- **Resume & crash recovery** — segment state persisted, continue after a restart
- **Mirror fallback** — automatic retry against backup mirrors, optional strict validation
- **Dedicated download window** — confirm → progress in one window, completion panel included
- **Live details** — speed, ETA, connections, chunk count, per-thread bars
- **Browser takeover** — the Edge extension hands downloads to SDM, its options page follows the app theme
- **System integration** — tray, autostart, completion and failure notifications, clipboard link detection
- **Looks** — four M3 themes, ambient glow, reducible large rounding, low-end fallback
- **Updates** — built-in GitHub Releases check with stable / preview channels

### Build it yourself

```bash
npm install
npm run tauri -- dev
npm run tauri -- build
```

Requires Node 20+, stable Rust and the WebView2 runtime (bundled with Windows 10/11).

### Where data lives

Settings, task history and segment state live in `%APPDATA%\dev.shizuna.sdm\` (`settings.json`, `tasks.json`). Upgrading **does not** touch that folder, so your settings and download history survive every update.

### Contributing

Developers are very welcome! Found a bug, have a question, or want a new feature? Please open an issue. Pull requests are welcome too — opening an issue first lets us agree on the change before you spend time on it.

## License

GNU Affero General Public License v3.0 (`AGPL-3.0-only`). You are free to use, study, modify and share it; if you run a modified version as a network service, you have to offer the corresponding source to its users.

## 许可证

GNU Affero 通用公共许可证第三版（`AGPL-3.0-only`）。可以自由使用、研究、修改和分发；如果把修改版作为网络服务提供给别人用，需要向使用者提供对应源码喵。
