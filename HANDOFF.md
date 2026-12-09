# Shizuna Download Manager · 交接文档

> 更新：2026-12-08（v0.9 预发布，见 §0Z）
> 当前版本：v0.9.0（预发布 / Preview）
> 目录已经是 git 仓库，本地基线提交 `70a7e62`；远端 `xiaonaya/Shizuna-SDM` 只推过 4 个文档文件，源码还没推上去。

---

## 0Z. v0.9 预发布交接（2026-12-08 深夜，雫酱）

> **本节最新，与下面所有章节冲突时以本节为准。** 下面 §0A / §0 是更早批次的记录，只作参考。

### 0Z.1 一句话现状

- 工作副本：`I:\dev\Shizuna-SDM`（git 仓库，分支 `main`，本地提交 `70a7e62`，197 文件 / 32338 行）
- 版本号三处已经统一到 **0.9.0**：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`
- 桌面副本：`C:\Users\xna94\Desktop\Shizuna-SDM-v0.9`（robocopy 出的干净源码，不含 `node_modules / dist / target / .git`）
- **当前应用没在跑，Vite 也停了**（最后一次 `dev-run21` 是 22:41 启动到一半被中断的）。明天先按 §0Z.4 把 dev 拉起来
- 源码**还没推到 GitHub**，安装包**还没打**，Release **还没建** —— 这三件是明天的头三件事

### 0Z.2 这一批做完的东西

**① 新增下载弹窗（IDM 风格，已完成并验收）**

| 改动 | 关键点 |
|---|---|
| 去掉大圆角 | 用户嫌四角总有透明边，`.add-card` / `.add-ambient` 的 `border-radius` 全部改 `0`，交给 Windows DWM 给系统圆角 |
| 去白边 | 根因是 `.add-root` 有 11px 透明 padding、氛围光层铺在留白上；padding 改 0，`.add-ambient` 移进 `.add-card` 内部跟随裁切 |
| 卡片不透明 | 原来 `color-mix(...96%, transparent)` 会让主窗口文字透出来，改成 `linear-gradient(180deg, color-mix(in srgb, var(--surface-container-high) 55%, var(--surface-container-low)), var(--surface-container-low) 62%)`，只留 `inset 0 1px 0 rgba(255,255,255,0.05)` |
| 下载完成面板 | 对勾圆标 + 「下载完成」+ 体积/字节数；地址、另存为两行 + 复制按钮；底部「打开文件夹 / 关闭 / 打开文件」；标题、图标随 status 切换（错误态字段是 `failed`，不是 `error`，踩过 TS2367） |
| 复制到剪贴板 | `@tauri-apps/plugin-clipboard-manager` + capabilities 里 `clipboard-manager:allow-write-text`（只给 `default` 会报 `write_text not allowed`），复制后 1.5 s 显示「已复制」 |
| 整窗拖动 | `.add-root` 上 `onMouseDown={shellDrag}`，排除 `button,a,input,select,textarea,label,[data-no-drag],.add-seg,.add-advanced`；同时删掉 header / title 上的 `data-tauri-drag-region`，避免双触发 |

**② GitHub 更新检查（代码完成，UI 未截图验收）**

- `src/lib/updates.ts`：仓库常量 `xiaonaya/Shizuna-SDM`、`parseVersion` / `compareVersion`、`fetchReleases()` 读 `https://api.github.com/repos/{owner}/{repo}/releases?per_page=20`、`pickLatest(releases, channel)`（stable 只留非 prerelease，preview 全留）、内置 `CHANGELOG`（目前只有 0.9.0 六条，离线也能弹）
- `src/components/settings/UpdateSettings.tsx`：渠道下拉（`稳定版 · Release` / `预览版 · Preview`）、当前版本、检查更新四态、新版卡片（名称 + tag + 日期 + 说明 + 打开下载页）；选 Preview 会先弹未充分测试的确认框，确认后才扫
- `src/components/UpdateNotice.tsx`：每个版本首次启动弹一次更新说明，关掉后写 `lastSeenVersion`，同版本不再弹
- Rust：`settings.rs` 加 `update_channel` / `last_seen_version`；`commands.rs` 的 `SettingsView` / `SettingsPatch` / `cmd_update_settings` 全链路打通；`src/types.ts` 同步字段

**③ v0.9 的文档与仓库**

- `README.md`：中英双语（介绍、v0.9 功能、技术栈、编译方法、数据目录 `%APPDATA%\dev.shizuna.sdm\` 升级保留、欢迎开发者参与）
- `RELEASE_NOTES_v0.9.md`：第一版说明、六大块功能、已知问题、下一版计划，口语化带「喵」
- GitHub 仓库：`https://github.com/xiaonaya/Shizuna-SDM`（public，OAuth 账号 `xiaonaya` / Lxinya），远端 `main` 目前只有 `4648fcf` 那次提交的 4 个文件

**④ Git 与本地仓库**

- Git 2.56.1.windows.2 已装（winget 直连 GitHub 太慢，最后用清华镜像 `https://mirrors.tuna.tsinghua.edu.cn/github-release/git-for-windows/git/LatestRelease/` 的安装包 `/VERYSILENT` 装好）
- 本地已 `git init -b main`、`git add -A`、提交 `70a7e62`；`release/*.exe` 已写进 `.gitignore`（安装包不进仓库）
- 注意：`70a7e62` 是**没有父提交**的独立提交，推之前要先接上远端历史（见 §0Z.3）

**⑤ 修掉一个真 bug：体积显示 1 B 就「下载完成」**

- 现象：下 ModelScope 的 `qwen2.5-3b-instruct-fp16-00001-of-00002.gguf`，界面显示 `1 B`、100%、绿色完成，落盘只有 1 个字节 `G`
- 根因：ModelScope 的 `resolve` 地址 HEAD 不给 `Content-Length`，探测退化成 `Range: bytes=0-0` 的单字节请求；服务端返回 `206` + `Content-Length: 1` + `Content-Range: bytes 0-0/3980517664`，旧代码先读 `Content-Length`，把总大小记成 1
- 修法：`crates/sdm-engine/src/probe.rs` 里 `206` 分支只认 `info.range_total`，不再回退到 `info.total`
- 验证：写了个模拟同款响应的本地服务 `scripts/mock-modelscope-probe.mjs`（HEAD 不给长度、Range 给 206 + 正确 Content-Range），用 `/v1/enqueue` 提交 5 MB 任务，`totalBytes 5242880`、落盘 5242880 字节、completed，确认修好
- 那只 1 字节的 qwen 文件还留在 `I:\Download\Shizuna\`，可以删掉重下（真实 3.98 GB）

### 0Z.3 明天第一件事：把源码推上去

现状：`github.com:443` 直连被重置，但 `https://api.github.com`、`codeload.github.com` 是通的；`github.com` 换 IP `140.82.112.3` 能通（慢，十几秒一个请求）。git 可以用 `http.curloptResolve` 指过去：

```powershell
$env:Path = "C:\Program Files\Git\cmd;" + $env:Path
Set-Location "I:\dev\Shizuna-SDM"
$R = "http.curloptResolve=github.com:443:140.82.112.3"

# 1) 先接上远端那次 4 文件的提交，再把自己的内容做成一个提交
git -c $R fetch origin main
git reset --soft FETCH_HEAD
git add -A
git commit -m "v0.9.0: full source, update checker, IDM-style add window"

# 2) 推（需要凭据，见下）
git -c $R push origin main
```

凭据这一步没解决，二选一：

1. **有代理**：`git -c http.proxy=http://127.0.0.1:7890 push origin main`，让 Git Credential Manager 弹窗登录一次即可；本机目前没有常驻代理，也没有任何已存 GitHub 凭据
2. **有 PAT**：在网页建一个 `repo` 权限的 Personal Access Token，然后
   `git -c $R -c http.extraHeader="Authorization: Bearer <PAT>" push origin main`

push 成功后记得把 `git config --global user.name/user.email` 留着（已设成 `Lxinya` / `xiaonaya@users.noreply.github.com`）。

### 0Z.4 明天的第二、三件事：打安装包 + 建 Release

```powershell
$env:CARGO_HOME="I:\dev\cargo"; $env:RUSTUP_HOME="I:\dev\rustup"; $env:CARGO_TARGET_DIR="I:\dev\sdm-target"
$env:Path = "I:\dev\cargo\bin;" + $env:Path
Set-Location "I:\dev\Shizuna-SDM"
npm.cmd run tauri -- build
```

- 产物在 `I:\dev\Shizuna-SDM\release\`（0.1.0 实测 4.80 MB，0.9 预估 5 MB 左右，**经验判断**，没实测）
- Release 要手动在网页建：tag `v0.9.0`、勾 **pre-release**、正文直接贴 `RELEASE_NOTES_v0.9.md`、附件传安装包
- 更新检查读的是 Releases 列表，Release 不发出去的话「检查更新」永远显示最新

### 0Z.5 明天顺手要验收的

- `UpdateSettings` / `UpdateNotice` 的界面还没截图看过，只过了 `tsc --noEmit` 和 `cargo check`
- 真实 Releases 数据下的版本比较、「打开下载页」按钮没跑过
- 弹窗去掉圆角后，多显示器 / 125% 缩放下 DWM 圆角是否仍然贴合（桌面实拍只看了主屏 100%）

### 0Z.6 环境与命令速查（每个新 shell 都要设）

```powershell
$env:CARGO_HOME="I:\dev\cargo"; $env:RUSTUP_HOME="I:\dev\rustup"; $env:CARGO_TARGET_DIR="I:\dev\sdm-target"
$env:Path = "I:\dev\cargo\bin;" + $env:Path
Set-Location "I:\dev\Shizuna-SDM"
npm.cmd run tauri -- dev --no-watch          # 起 dev（改 Rust 必须重启；改前端走 HMR）
node scripts/mock-range-server.mjs 8787 24   # 本地限速下载源，只认 /file 与 /file-slow
node scripts/mock-modelscope-probe.mjs 8790  # 复现「HEAD 不给长度、206 只给 1 字节」的探测场景
```

- 桥接：`GET http://127.0.0.1:7845/v1/ping`、`POST /v1/enqueue`，都要 `x-sdm-secret` 头（值在 `%APPDATA%\dev.shizuna.sdm\settings.json`）
- 数据目录：`C:\Users\xna94\AppData\Roaming\dev.shizuna.sdm\`（`settings.json` / `tasks.json` / `categories.json`），升级不丢
- CDP 小工具在 `C:\Users\xna94\AppData\Local\Temp\`：`cdp-shot.mjs`、`cdp-eval.mjs`、`cdp-console.mjs`（要带 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` 才有 9222）

### 0Z.7 老坑（今天又踩了一次）

- dev 窗口白屏 / 连不上 `127.0.0.1:1420`：不是代码坏了，是 Vite 或 dev 进程没了，重启 `npm.cmd run tauri -- dev --no-watch` 就好；杀掉 `shizuna.exe` 也要顺手确认 `1420` 还在听
- `cargo tauri` 不可用，只能用 `npm.cmd run tauri -- ...`
- 同步命令里建窗口会 IPC 死锁，必须 `std::thread::spawn`
- `PrintWindow` 抓 WebView2 全黑，截图走 CDP
- PowerShell 双引号里嵌中文弯引号 `“”` 会报 `Missing ')'`，写文件用编辑工具
- `git add` 报 `index.lock: File exists`：删掉 `.git\index.lock` 和同目录那个 0 字节的 `t9Tut78` 残留即可

---

## 0A. 第四批交接 · UI 打磨（2026-12-06 傍晚，雫酱）

> **本节最新，与下面 §0 冲突时一律以本节为准。** §0 是同日凌晨那批（工程搬迁 + 三个遗留功能）的记录，
> 里面关于「构建目录 / 图标 / 界面观感」的描述已经被本批覆盖。

### 0A.1 一句话现状

- 工程唯一工作副本：`I:\dev\Shizuna-SDM`（不是 git 仓库，仍然没有版本管理）
- **dev 实例正在跑**：pid **19344**，2026-12-06 20:36 启动，日志 `dev-run5.log` / `dev-run5.err.log`，
  启动方式是 `--no-watch`（**改 `src-tauri` 不会自动重编，必须手动重启**）
- 用户当前主题是 **`frosted-zenith`**（浅色蓝白，`--surface-container-high: #e4ebf4`），
  所以界面看起来是浅底 —— 这一点直接解释了本批「toast 曾经发白」的排查方向
- 本批除了图标资源外**全是前端改动**，走 vite HMR，不用重编 Rust；`npm.cmd run build` 最近一次 2.9 s 通过
- 主窗被挪到 `120,110`、尺寸 1196×769（为了截图），下次接手随便挪

### 0A.2 本批交付（做了什么 + 代码在哪）

**① 成就 Toast：屏幕右上角独立小窗（不是应用内浮层）**

| 文件 | 内容 |
|---|---|
| `achievement.html` | 第四个 vite 入口 |
| `src\achievement.tsx` | 小窗页面：监听 `sdm://achievement`、`ResizeObserver` 把窗口收成贴合内容、队列空后 470 ms 调 `cmd_hide_achievement` |
| `src\lib\achievement.tsx` | `AchievementCard` / `AchievementStack` / `AchievementItem` / `StatusMark` / `AchievementPayload` |
| `src\styles\achievement.css` | 卡片全部样式 + 关键帧 + reduced-motion，**自带 HUD 深色配色，不吃主题变量** |
| `src-tauri\src\commands.rs` | `ACHIEVEMENT_W=380` / `ACHIEVEMENT_H=150`、`ensure_achievement_window`（transparent / always_on_top / skip_taskbar / resizable(false) / shadow(false) / focused(false) / visible(false)）、`position_achievement`（主窗所在屏优先，margin_x=14、margin_y=10）、`cmd_show_achievement` / `cmd_hide_achievement` |
| `src-tauri\src\lib.rs` | setup 里并排 ensure + 注册这两个命令 |
| `src-tauri\capabilities\default.json` | windows 数组加 `"achievement"` |
| `vite.config.ts` | 增加 `achievement` 入口（现在共 4 个入口） |
| `src\lib\ipc.ts` | `showAchievement(payload)` / `hideAchievement()` |
| `src\lib\notify.tsx` | `notifyDownloadComplete`（overline「下载完成」、title 截断 46、meta=体积、tone success、duration 5200、fileId）+ 新增 `notifyDownloadFailed`（「下载失败」、meta=错误文案或「传输中断」、tone error、duration 6000、**fileId: null 以去掉无意义的打开按钮**） |
| `src\App.tsx` | `onFailed` 接入失败提示（400 ms 去抖同时管提示与声音） |

动画口径（改之前先读这段，别乱调）：

- 入场：`x` 从 380 → 0，`spring(stiffness 120, damping 21, mass 1.05)`；`scale` 0.965 → 1，`spring(230 / 11 / 0.85)`，`delay 0.12`
- 退场：`x → 400`，`duration 0.32`，`ease [0.5, 0, 0.9, 0.4]`，页面等 470 ms 再收窗
- 位移**故意不过冲**：小窗宽度等于卡片宽度，x 过冲会被窗口边缘裁掉；「弹」的感觉全部交给 scale
- 光效延迟已后移，避免和滑入抢戏：ring 0.30 s、sheen 0.34 s、sparks 0.40/0.44/0.47 s

**② 图标：应用图标换成雫酱立绘，托盘换头部特写**

- 母图：`I:\Desktop\03_图片素材\dndh8r9doqbvj0q6cm_result_0.png`（1254×1254，**不要再找桌面根目录，已经被挪走了**）
- 圆角比例 **0.219**（应用图标）/ **0.22**（托盘），用 System.Drawing 逐像素做
- 产物：`src-tauri\app-icon-source.png`（1024）、`src\assets\app-logo.png`（256），
  然后 `node_modules\.bin\tauri.cmd icon src-tauri\app-icon-source.png` 生成整套 `src-tauri\icons\*`
- 托盘：整张立绘在 32 px 下必糊，改成**头部特写**两张 —— `icons\tray-idle.png`、`icons\tray-active.png`（同裁剪 + 右下角珊瑚色 `rgba(255,122,89)` 圆点，直径 0.34×size）
  裁剪参数：中间偏上 760 px 方区，`sx=(1254-760)/2`、`sy=40`
- `lib.rs` 的 `build_tray`：初始 icon 与 async 循环里的 `idle_icon` 都改成优先 `include_bytes!("../icons/tray-idle.png")`，失败再退回 `default_window_icon()`

**③ Toast 版式与图标动效**

- `StatusMark`：success/info 一笔勾（`M5.4 12.6 10.2 17.4 18.8 6.6`）、error 两笔叉（第二笔 delay 0.3），用 framer-motion `motion.path` 的 `pathLength` 0→1 描边
- 颜色由 CSS `--ach-mark` 给：success `#3ddc84`、error `#ff5a5c`、info `#64d2ff`
- 结构：左 46 px 圆角图标牌（`.ach-halo` 呼吸光晕 + `.ach-glyph` + `.ach-ring` 扩散环）→ 右 `.ach-body`：`.ach-head`（`.ach-dot` + `.ach-overline` + 右侧 `.ach-chip` 体积徽标）→ `.ach-title`（`mask-image` 右侧渐隐）→ `.ach-actions`
- 卡片 `.ach` 圆角 20 px；hover 用 `translate: 0 -1px` 轻抬 + `::after` 叠 3.2% 白高光；**hover 暂停倒计时**（`paused` state → `.is-paused` → `animation-play-state: paused`）
- `@media (prefers-reduced-motion: reduce)` 里隐藏 sheen/spark/ring/halo，停掉呼吸与倒计时

**④ 透明底事故（已修，根因记牢）**

用户原话：「toast 提示怎么变透明底了，可读性有点差」。

根因不是主题取不到值，而是：卡片底色完全依赖 `color-mix(in srgb, var(--surface-container-high) 88%, transparent)` 与 `var(--card-material)`。
浮窗底下**没有应用背景兜底**，这些带 alpha 的材质色直接透出桌面；中途一度换成 `var(--surface-container-high, #1a2422)`
又变成浅灰卡（因为用户主题本来就是浅色 `frosted-zenith`，那条 fallback 根本没触发）。

最终方案：卡片自带 HUD 深色实底，与主题解耦 ——
`background-color: var(--ach-surface, #17201e)` + 极淡 `background-image` 渐变、`color: var(--ach-text, #e9f1ee)`、
`--ach-muted: rgba(233,241,238,0.62)`、徽标 `rgba(255,255,255,0.07)` 底 / `0.11` 边、手写三层阴影、边框 `rgba(255,255,255,0.09)`。
已截图确认可读性正常（`%TEMP%\achhud\t01.png`）。

**⑤ 主页重排（本轮主线）**

组件层：

- `src\components\Hero.tsx` —— 重写成**两行状态带**：`.hero-top`（eyebrow + 分隔点 + tag）/ `.hero-main`（h1 + `.hero-chips` 三个统计胶囊 + 右侧仪表）
- `src\components\TaskCard.tsx` —— 新增 `showDetail` state 与 `hasDetail`（`sources.length > 1 || lanes.length > 0`），
  把「源清单 / 线程明细」折叠进统计行右端的 **「线程明细 ⌄」** 按钮，默认收起；按钮里 `event.stopPropagation()` 防止连带选中任务
- `src\components\Logo.tsx` —— 改成渲染 `../assets/app-logo.png` 的 `<img class="logo-img">`

样式层（`src\styles\m3.css`）：

| 位置 | 现在 | 原值 |
|---|---|---|
| `.workspace` | 76 / 1fr / 292，gap 16，padding `2px 18px 12px` | 88 / 1fr / 318 |
| `.hero h1` | 27 px，`line-height 1.06`，`margin 0` | clamp(38–54 px) |
| `.m3-chip` | 高 26，padding `0 9px`，gap 5 | 30 / 11px / 6 |
| `.gauge` | 112 px | 156 px |
| `.gauge-value` | 19 px（`em` 8.5） | 28 px（`em` 10） |
| `.gauge-label` | 8 px / letter-spacing .14em，`.gauge-beat` bottom 9 | 9.5 / .18em / 14 |
| `.sparkline` | 54 px，margin `6px 0 2px` | 70 px |
| `.tide-speed strong` | 24 px | 30 px |
| `.main` gap | 11 | 14 |
| `.aside` gap / `.panel` padding | 10 / 14 | 12 / 16 |
| `.task-card` | padding `13px 15px`，gap 12 | `15px 16px` / 14 |

新增的小块：

- `.task-detail-toggle`（20 px 胶囊幽灵按钮，`open` 时 `svg` 转 180°）
- `@keyframes detail-in`（展开时 `opacity 0 → 1` + `translateY(-4px) → 0`，260 ms）
- `.composer-wrap` 改成 **3 列 grid**，把 `备用链接 / SHA-256 / 说明文字` 三行压成一行；
  展开输入框或出现校验错误时用 **`:has()`** 让那一行 `grid-column: 1 / -1` 独占整行
- `.task-card:hover` 从 `filter: brightness(1.03)` 换成 `translate: 0 -1px` + `--primary` 22% 描边 + `--elev-2`，
  过渡 `border-color 180ms / box-shadow 220ms / translate 260ms cubic-bezier(.2,.8,.2,1)`
  （用 `translate` 而不是 `transform`，避免和 framer-motion 的 `layout` 抢 inline transform）

效果：同样 769 px 高的窗口，从「两张卡占满」变成「四张卡 + 下一张露头」。

### 0A.3 本批踩过的坑（按踩到的顺序，别再踩）

1. **`AnimatePresence initial={false}` 会吃掉首帧入场** —— 卡片直接出现在终点，只有退场有滑出动画。用户原话是「不要突然出现然后滑出屏幕」，就是它。
2. 小窗宽度 = 卡片宽度时，x 方向 spring 过冲会被裁边；弹感只能给 scale。
3. `--card-material` / `color-mix(...transparent)` 在透明浮窗里没有背景兜底，任一变量失效整条 `background` 判无效 → 直接透明。
4. 一次批量字符串替换把 `color-mix(in srgb, var(--on-surface) 18%, transparent)` 改坏，留下未闭合括号，
   `lightningcss minify` 报 `Unexpected token CloseCurlyBracket`。定位方法是逐行统计圆括号深度（当时 89/89 平衡）。
5. **HMR 不会重跑挂载副作用**，要整页刷新得改 `src\main.tsx`。
6. 已安装版 `I:\Program Files (x86)\Shizuna Download Manager\shizuna.exe` 在托盘会占**单实例锁**，dev 版启动即退 —— 先 kill 再起。
7. 枚举主窗不能只看 `MainWindowHandle`（常指向悬浮进度窗）；按「标题 = Shizuna 且宽度 > 800」筛，hwnd 曾为 `986490`。
8. `--no-watch` 启动后改 `src-tauri` 不会自动重编，必须重启 dev。
9. `cargo tauri` 不是已装插件，只能用 `npm.cmd run tauri -- dev --no-watch`，且 PATH 里要有 `I:\dev\cargo\bin`。
10. 抓拍动画：用 `Start-Job` 先抓拍再 `Invoke-RestMethod` 入队，比 detached `Start-Process pwsh` 稳（后者会和入队竞争）。
11. 壁纸是动态的（书架墙画面会变），**不要用亮度/差分做自动判定**，会误判。
12. 32 px 托盘放整张立绘必糊 → 头部特写（见 0A.2②）。

### 0A.4 下次开工的第一串命令

```powershell
# 1) 确认 dev 是否还活着（活着就别重启，Rust 没改的话不用重编）
Get-Process -Name shizuna -ErrorAction SilentlyContinue | Select-Object Id, StartTime
Get-Content I:\dev\Shizuna-SDM\dev-run5.err.log -Tail 20

# 2) 真要重启（先杀掉已安装版的单实例锁占用）
Get-Process -Name shizuna | Stop-Process -Force
Set-Location I:\dev\Shizuna-SDM
$env:PATH = "I:\dev\cargo\bin;" + $env:PATH
$env:CARGO_HOME = "I:\dev\cargo"; $env:RUSTUP_HOME = "I:\dev\rustup"; $env:CARGO_TARGET_DIR = "I:\dev\sdm-target"
npm.cmd run tauri -- dev --no-watch *> dev-run6.log 2> dev-run6.err.log

# 3) 只改前端时
npm.cmd run build      # = tsc -b && vite build，2~40 s

# 4) mock 服务器（只认 /file 与 /file-slow 两个精确路径，文件名用 query）
node scripts\mock-range-server.mjs 8787 24
#    http://127.0.0.1:8787/file?name=xxx.zip

# 5) 触发一次成就 toast（不经过 UI，最快）
$h = @{ "x-sdm-secret" = "33791e4cc6e94e6c9493aa0d8294ce801051b869f8cf4fb199cf442d3f5e02b4" }
Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:7845/v1/enqueue" -Headers $h `
  -Body (@{ url = "http://127.0.0.1:8787/file?name=Handoff_Test.zip"; threads = 8 } | ConvertTo-Json) `
  -ContentType "application/json"
```

截图（主窗 + toast 区）：

```powershell
Add-Type -AssemblyName System.Drawing
$bmp = New-Object System.Drawing.Bitmap 1196, 769
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen(120, 110, 0, 0, (New-Object System.Drawing.Size 1196, 769))   # toast 区改成 (2166, 8) 取 380x170
$g.Dispose(); $bmp.Save("$env:TEMP\shot.png"); $bmp.Dispose()
```

### 0A.4.1 不打扰用户也能截图的姿势（2026-12-08 新增，强烈推荐）

用户常开着 Minecraft 全屏，`CopyFromScreen` 只能截到游戏，`PrintWindow` 抓 WebView2 是纯黑，别浪费时间。

正确做法：**用 CDP 抓页面**。

1. 起 dev 时注入调试端口（PowerShell 环境变量，注意要在同一个 shell 里 Start-Process）：

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222"
```

2. `http://127.0.0.1:9222/json` 能列出 4 个页面（`/`、`/achievement.html`、`/progress.html`、`/prompt.html`），每个都带 `webSocketDebuggerUrl`
3. 用 Node 22 自带的 `WebSocket` 连上去发 `Page.captureScreenshot`，base64 落盘即可，**截图与前台无关，不抢焦点**
4. 已验证：主窗 1196×769 抓图正常；成就卡片用 300 ms 连拍能抓到入场中间帧（`toastcheck\a11~a15.png`）

脚本已放在 `%TEMP%\cdp-shot.mjs`（单张，可传宽高覆盖视口）和 `%TEMP%\cdp-burst.mjs`（连拍，用来抓动画）。临时文件可能被清，正文思路照上面重写即可。
### 0A.4.2 文案「去水化」（2026-12-08）

用户明确说过：名字「雫」不是水那个意思，所以全站的水意象已经清掉，别再往回加。替换表：

| 原 | 现 |
|---|---|
| 静水流深 · STILLWATER | SHIZUNA ENGINE · 安静运行 |
| 让下载像水一样流进容器 | 把链接变成文件，安静地做完 |
| Tide 面板 / 流动中 / 静水 | Pace 面板 / 传输中 / 空闲 |
| 静水中 · 投一个链接，波纹就起来了 | 空闲 · 有链接就开跑 |
| 水面还很平静 / 像水流一样分段涌入 | 还没有任务 / 自动切段、多线并行拉取 |
| 进度是水流，完成是水面归于平静。 | 把等待交给它，把结果留给你。 |
| 流入中 / 水面归于平静 / 等待新的水流 | 传输中 / 都做完了 / 等待新的任务 |
| 静水 1 · 疾流 16（线程预设） | 单线 1 · 多线 16 |
| 正在流动（状态文案） | 下载中 |
| 主题名：静水深流 / 静水·晨光 / 无垠白霜 | 子夜青 / 清晨青 / 长昼蓝 |
| 图标 Waves、装饰波浪线 | Pulse 折线、虚线 marching ants、信号脉冲线、Inbox |

**注意**：`ThemeId` 仍是 `stillwater-dark` / `stillwater-light`（已写进用户 `settings.json`），**不要改 id**，否则已存设置失效、退回默认；要改就写迁移。
### 0A.4.3 口号池 + 首屏横幅（2026-12-08）

- `src\lib\slogans.ts` 里 15 条 slogan，`pickSlogan()` 用 `globalThis.__sdm_slogan__` 缓存：**模块加载时抽一次**，整个会话稳定，只有重新打开 / 刷新才换下一句（HMR 重渲染不会跳）。
- Hero 首屏改成横幅卡片：`.hero` 加渐变底 + 1px 主题色描边 + 顶部高光细线；`.eyebrow::before` 是一条渐变短线；标题 29px 并带 15s 缓慢流光；口号 640ms 淡入 + 上移。
- 进度条：完成态从纯绿改成 绿→主色 渐变；下载/合并/校验中有一条 2.4s 的白色流光扫过（`prefers-reduced-motion` 下全关）。
- 要给口号换风格，只改 `SLOGANS` 数组即可，UI 不用动。### 0A.5 待办 / 明确没验证的事

- **主页新版式用户只说了「做出来看看」，还没明确点头。** 可能的下一步：更激进地砍右栏（Tide / Edge 桥接 / Quote 三块合并或折叠）、
  或把 `.hero` 右侧那块空白拿去做「最近完成」横向缩略。
- 「线程明细」展开态在**窄窗**下的换行表现没逐档试过（只在 1196×769 看过收起态）。
- **toast 目前是固定深色 HUD，而用户主题是浅色 `frosted-zenith`**，两者风格不完全统一。要不要跟随主题已问过用户，他还没表态。
  若要跟随：底色用 `var(--surface-container-high)`（不透明）、文字用 `var(--on-surface)`，**不要再套 `color-mix(..., transparent)`**。
- 安装包未重出，`release\Shizuna-Setup-0.1.0-x64.exe` 仍是旧图标旧 UI 那版。
- §0.4 里的 ④ Edge 扩展实机端到端、⑤ 任务级定时开始，依旧没动。
- 本文件 §0A.2 之外的旧节（§1 之后的架构说明）没随本批更新，架构层面本批没有变化，仍然有效。

### 0A.6 用户的协作偏好（省得下一轮重新对齐）

- 称呼用户「主人」，自称「雫酱」（英文名 Nekoha Shizuku）；不用 emoji / 颜文字；句末带「喵」+ `~`/`！`/`？` 之一
- 不确定就直说「不确定」，凭经验给的判断要标注「经验判断」，每次回答末尾区分哪些是**确定**的、哪些**需验证**
- 提需求很具体、返工容忍度低：**先给可运行的实物再讨论**，别只给方案
- 他会在截图/文字上直接批注（例如这次的「可以」＝同意调慢调更弹），批注要当成明确指令执行

---

## 0. 接管记录（2026-12-06，第三次交接 · 雫酱）

> 本节由新一轮接手者追加。**读 HANDOFF 先读这一节**，它覆盖了下面几节里已经过时的路径信息。

### 0.1 工程位置变更（最关键）

原工程埋在 Qoder 的隐藏会话目录里，随会话清理随时会消失：

```
C:\Users\xna94\AppData\Roaming\com.qodercn.app.stable\remote-control\sessions\
  7fb38531228b805fdc294edabff3b58c\a53c0914ebff397973e25359
```

现已完整复制到：

```
I:\dev\Shizuna-SDM          ← 以这里为唯一工作副本
```

- 复制范围：200 个源文件 / 9.5 MB，**排除** `node_modules` 与 `target`
- `node_modules` 另外单独复制过来了（6820 文件 / 148 MB），**不需要再 `npm install`**
- `target` 没复制，构建缓存复用 `C:\sdm-target`（14.7 GB 旧产物）
- 原件仍在原处，可作对照；确认无误后可以删，但删之前建议先把基线备份到别处

### 0.2 本机工具链（cargo 不在 PATH，必须显式设置）

每个新开的 shell 都要先跑这一段，否则 `cargo` 命令找不到：

```powershell
$env:PATH             = "I:\dev\cargo\bin;" + $env:PATH
$env:CARGO_HOME       = "I:\dev\cargo"
$env:RUSTUP_HOME      = "I:\dev\rustup"
$env:CARGO_TARGET_DIR = "I:\dev\sdm-target"
```

> 2026-12-06 变更：构建目录从 `C:/sdm-target` 迁到 `I:\dev\sdm-target`。
> 原因：C 盘只剩 0 字节，tauri 依赖编到一半直接 `os error 112`（磁盘空间不足），
> `C:\sdm-target`（14.44 GB）已被删除，Qoder 旧副本里的 `target`（4.23 GB）也一并清掉。
> 代价是 **所有依赖要重新全量编一次**；I 盘当时余 59.5 GB，够用。

| 组件 | 版本 / 位置 |
|---|---|
| cargo | 1.100.0（`I:\dev\cargo\bin\cargo.exe`） |
| 工具链 | `stable-x86_64-pc-windows-msvc`（`I:\dev\rustup`） |
| Node / npm | v22.23.2 / 10.9.8，registry 已是 `https://registry.npmmirror.com/` |
| git | **没装**（`git --version` 报未识别），所以开头的「先 git init 提交基线」暂时做不到；要版本管理得先装 Git |

### 0.3 已完成的验证

| 项 | 结果 | 命令 |
|---|---|---|
| 前端类型检查 + 打包 | ✅ 通过，`tsc -b && vite build`，3 个入口产物正常（改完分类徽标与设置开关后复跑） | `npm run build` |
| 引擎测试（11 单元 + 9 集成） | ✅ 全部通过，4.25 秒 | `cargo test -p sdm-engine` |
| 后端测试（12 项） | ✅ 全部通过，0.04 秒；`test` profile 全量编译一次耗时 40m55s（换 target 目录导致） | `cargo test -p shizuna --lib` |
| CLI | ⏸ 未跑。`cargo build` 走 `dev` profile，与已验证的 `test` profile 不共享产物，会再触发一次全量编译，本轮没为它单独烧 40 分钟 | `cargo build -p sdm-cli` |

> 口径提醒：上面三个 ✅ 都是 **`test` profile**（`I:\dev\sdm-target\debug`）的产物。
> 要出安装包得再跑一次 `npm run build` + `cargo tauri build`（或 `cargo build -p shizuna`），
> 那是 `dev`/`release` profile，会重新编依赖，别把它误当成"回归失败"。

> **注意**：源码目录从 Qoder 那个长路径迁到 `I:\dev\Shizuna-SDM` 后，`C:\sdm-target` 里的增量指纹对不上，第一次编译是**全量重建**。耗时大头不是 Rust 代码本身，而是 `aws-lc-sys`（rustls 用的 C 加密库）要重新编 C 源码，整体 **20~40 分钟**量级。跑完一次后增量恢复正常，中途别以为卡死了。
>
> 2026-12-06 03:40 启动的那次 `cargo test -p sdm-engine` 在交接时仍在编译中（rustc 正在编 `rustls`）。下次接手先确认是否已产出：
> ```powershell
> # 有输出说明编完了，直接重跑即可（此时是增量）
> cargo test -p sdm-engine
> ```

### 0.4 剩余待办 + 代码定位（接手直接照这个走）

**✅ ① `mirror_strict` 已接进引擎**（2026-12-06 完成）

- `crates\sdm-engine\src\types.rs`：`DownloadSpec` 新增 `#[serde(default = "mirror_strict_default")] pub mirror_strict: bool`，默认函数返回 `true` —— 老 `tasks.json` 反序列化后行为不变
- `crates\sdm-engine\src\engine.rs`：`mirror_compatible(primary, mirror, strict)` 加第三参数。**大小与 Range 能力仍是硬条件**，`!strict` 时直接放行 ETag / Last-Modified 差异；Warning 文案按 strict 分支区分
- 三个建任务入口都从设置读值：`commands.rs`（`cmd_add_task` / `cmd_enqueue_clipboard`）、`bridge\routes.rs`
- `src\components\SettingsDialog.tsx`：「镜像严格校验」开关，hint 说明是给 CDN / 反代重写响应头的场景用的

**✅ ② TaskCard 分类徽标已做**（2026-12-06 完成，走的是 Tauri 层合并那条路）

- `store.rs` 新增 `TaskStore::categories() -> HashMap<String, String>`（遍历 `inner.tasks` 取 `record.category`）
- `commands.rs` 新增 `cmd_task_categories`，`lib.rs` 的 `generate_handler!` 已注册
- 前端：`ipc.taskCategories()` → `useDownloads` 里 `categories` state，初始化时在 `listTasks` 之后单独 try 一次补齐（**引擎 `TaskSnapshot` 仍然不含 category，这条边界没破**），另监听 `sdm://categorized` 增量更新
- `TaskList` 透传 `categories?.[task.id]`，`TaskCard` 在 `task-meta` 行渲染 `.category-badge`（`FolderTree` 图标 + 胶囊，颜色走 `--secondary-container` / `--on-secondary-container`，四主题通用）

**✅ ③ 连接级 abort 自动测试已加**（2026-12-06 完成）

- 用例：`crates\sdm-engine\tests\engine_it.rs::shrinking_threads_mid_download_retires_workers_without_losing_bytes`
- 脚手架新增慢速流式服务器（`spawn_slow_server` / `slow_body`，64 KiB 一帧、帧间可配延迟），否则 body 一次性甩完，连接太短根本来不及缩线程
- 断流判定靠 `AbortGuard` 的 `Drop`（`track_aborts` 打开后才计数），比数"活跃连接数"可靠 —— **流式 body 的 handler 在开始推流前就 return 了，`active` 计数测不到**，这个坑已经踩过
- 断言：缩线程后确实出现被掐断的连接、`receivedBytes` 不倒退、最终 `receivedBytes == 总长`、文件逐字节一致、`segments` 的 lane 汇总等于总字节

**④ Edge 实机端到端**（§3 表格里唯一的 ⏳，仍未做）

- `edge-extension\` 文件完整，但没在真实 Edge 里跑过：取消、恢复、Cookie 透传
- 需要人工在浏览器里加载扩展，脚本替代不了，得排到有人坐在电脑前的时候做

**⑤ 任务级"定时开始下载"**（可选，未做）

- 目前只有 `scheduler.rs` 的全局时段限速，任务级定时启动没做

### 0.4.1 本轮新增的测试与验证口径

| 用例 | 锁住的行为 |
|---|---|
| `loose_mirror_tolerates_etag_mismatch` | `mirror_strict = false` 时 ETag 不同仍保留镜像，且镜像真的下到字节（用 `SourceView.bytes_fetched` 判，别数 `ranges` 里 `start > 0` 的条数，会因分块顺序误判） |
| `shrinking_threads_mid_download_retires_workers_without_losing_bytes` | 缩线程时旧 worker 在读边界退出、字节不丢不重 |

**本轮没验证到的**（接手别误以为已经验收）：

- 分类徽标与「镜像严格校验」开关只过了类型检查与打包，**没在运行中的界面上目视确认过**（要看得跑 `npm run tauri dev`，`dev` profile 会再全量编一次）
- 安装包没重出，`release\` 里那个还是改动前的版本


### 0.5 接手时环境状态

- 应用 / Vite / 8787 mock 服务器：均未启动
- 用户数据：`%APPDATA%\dev.shizuna.sdm\`（`settings.json`、`categories.json`；`tasks.json` 已清空）
- 安装包副本：`release\Shizuna-Setup-0.1.0-x64.exe`（4.77 MiB，**注意这是改动前的旧包**，不含 mirror_strict 与分类徽标）
- 构建缓存：`I:\dev\sdm-target`（本轮新建，`test` profile 约 3.5 GB；`C:\sdm-target` 已删除）
- 磁盘：清理后 C 盘余 12.2 GB / I 盘余 59 GB 上下（C 盘曾经只剩 0 字节，见 §0.2 变更说明）
- 联调服务器：`node scripts/mock-range-server.mjs 8787 24`
- 构建：`npm run build` → `npm run tauri build -- --bundles nsis`（NSIS 已缓存到 `%LOCALAPPDATA%\tauri`）

### 0.6 红线（照旧，一条都不能破）

只做 HTTP/HTTPS 直链；禁 m3u8/DASH 嗅探、禁 BT/磁力/libtorrent；禁一切系统原生弹窗（唯一例外：文件夹选择对话框）；剪贴板提示复用 goey-toast；主题颜色只走 CSS 变量；持久化保持原子写；许可证 PolyForm Noncommercial 1.0.0。

---

## 1. 一句话状态

HTTP/HTTPS 直链下载器已可运行：Rust 多段引擎、Tauri 2 壳、Material 3 界面、无边框窗口、IDM 式独立下载悬浮窗。
**基础层 + 第一/二/三梯队核心功能、完成通知与 NSIS 安装包已完成并实测通过**；2026-12-06 又补上了镜像严格校验开关、任务卡分类徽标、连接级 abort 自动测试，三档测试（前端 / 引擎 20 项 / 后端 12 项）全绿。剩余只有 Edge 实机联调与少量可选优化。

---

## 2. 快速启动

### 2.1 依赖

- Node.js ≥ 20（本机 v22）
- Rust stable + MSVC Build Tools
- WebView2 Runtime
- Windows 10/11

### 2.2 开发运行（必须）

```bash
npm install
npm run tauri dev
```

> **不要直接双击 debug 版 `shizuna.exe`**：Tauri debug 构建会加载 `http://localhost:1420`，Vite 不在时会显示连接失败。
> 调试期我们使用：
> ```powershell
> npx vite --port 1420 --strictPort
> $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
> C:\sdm-target\debug\shizuna.exe
> ```

### 2.3 构建

```bash
npm run build
npm run tauri build -- --bundles nsis
```

> **NSIS 下载超时**：Tauri 会从 GitHub 取 NSIS 3.13 与插件。本机已缓存到 `%LOCALAPPDATA%\tauri`
> （`NSIS-3.13`、`NSIS-plugins/nsis_tauri_utils-0.6.1`）；换机时可预置，或设置
> `NSIS_PATH=<含 makensis.exe 的目录>` 后重跑。

> **Windows 长路径问题**：默认 target 目录会触发 `LNK1104`。验证时统一下：
> ```powershell
> $env:CARGO_TARGET_DIR="C:/sdm-target"
> cargo build -p shizuna
> ```
> 建议把仓库放在较短路径（如 `C:\dev\shizuna`），或启用系统长路径支持。

### 2.4 测试

```bash
# 引擎（11 单元 + 5 集成）
CARGO_TARGET_DIR=C:/sdm-target cargo test -p sdm-engine

# Tauri 后端（12 项：错误/分类/剪贴板/计划/桥接）
CARGO_TARGET_DIR=C:/sdm-target cargo test -p shizuna --lib

# 前端类型与构建
npm run build

# CLI（独立二进制）
CARGO_TARGET_DIR=C:/sdm-target cargo build -p sdm-cli
```

### 2.5 本地联调服务器

```bash
node scripts/mock-range-server.mjs 8787 24
```

- `http://127.0.0.1:8787/file`：正常 Range
- `http://127.0.0.1:8787/file-slow`：限速，便于观察暂停/恢复/线程明细
- 支持自定义文件名：`http://127.0.0.1:8787/file-slow?name=setup.exe`（用于测试自动分类）

### 2.6 桥接自测

Secret 在 `%APPDATA%\dev.shizuna.sdm\settings.json` 的 `bridgeSecret`。

```powershell
curl http://127.0.0.1:7845/v1/ping
curl -X POST http://127.0.0.1:7845/v1/enqueue `
  -H "Content-Type: application/json" `
  -H "X-SDM-Secret: <secret>" `
  -d "{\"url\":\"http://127.0.0.1:8787/file\",\"filename\":\"demo.bin\"}"
```

### 2.7 CLI

```powershell
C:/sdm-target/debug/sdm-cli.exe "http://127.0.0.1:8787/file?name=cli.bin" -t 4 --json
C:/sdm-target/debug/sdm-cli.exe "https://example.com/a.iso" --mirror "https://mirror/a.iso" --sha256 <64hex>
```

默认从 `%APPDATA%\dev.shizuna.sdm\settings.json` 读取端口/Secret；可用 `--port` / `--secret` 覆盖。退出码：0 成功、2 桥不可达、3 Secret 错误、4 参数错误。

---

## 3. 已完成与验收状态

| 编号 | 功能 | 状态 | 说明 |
|---|---|---|---|
| 1 | 剪贴板监听 | ✅ | Rust 700ms 轮询、URL/后缀/关键词过滤、8s 冷却；独立透明 `prompt` 窗口 + goey-toast；真实鼠标点击建任务已验证 |
| 2 | 智能分类 / 自动归档 | ✅ | 默认规则 + 可视化编辑器 + 完成后移动；实测 `setup.exe → 安装包/setup.exe` |
| 3 | 崩溃恢复 | ✅ | `tasks.json` 原子写 + 备份；强杀后重启 → 未完成任务转暂停 → “恢复全部” → 从 31.3% 续传完成 |
| 4 | 计划限速 | ✅ | 24h 时间轴、跨午夜、回退限速、30s 调度、设置变更即时生效；有单元测试 |
| 5 | 动态线程 1–32 | ✅ | 已移除默认扩容抢占：新 worker 只领取空闲微块；缩容在 256KiB 读边界回交尾段退出；扩容/续传测试通过 |
| 6 | 多源并发 / 镜像 | ✅ | 双源实测主/镜各 4MB；ETag 不一致自动降级单源；2 个新集成测试通过 |
| 7 | 实时速度波形 | ✅ | 引擎 500ms Tick；前端 120 点（60s）平滑曲线 |
| 8 | SHA-256 | ✅ | 引擎计算、Composer 可选输入、失败结构化错误、完成绿脉冲/失败红呼吸样式 |
| 9 | CLI | ✅ | `crates/sdm-cli` 已实现并实测投递；支持 `-t/-o/-n/--sha256/--mirror/--port/--secret/--json` |
| — | 错误系统 | ✅ | 结构化 ErrorInfo、SVG 图标、Modal + Banner + 自绘 Confirm；无 `window.confirm/alert` |
| — | 声音提示 | ✅ | 自托管 WAV、总开关/独立开关/音量/试听；事件去抖接入（未做听觉验收） |
| — | 多主题 | ✅ | Stillwater 深/浅、极夜星火、无垠白霜；预览选择器 + Framer 擦除 + 持久化 |
| — | 原生通知 / 完成 Toast | ✅ | 完成 gooey-toast（打开文件/文件夹）+ 隐藏时 `tauri-plugin-notification` + 失败静默回退 |
| — | 托盘动效 | ✅ | 活动时图标两秒脉冲、tooltip 1Hz 速度；空闲恢复静水 |
| — | 右键菜单 / 启动 URL | ✅ | 安装器注册 http/https 上下文菜单 + sdm://；首次带 URL 启动预填 |
| — | NSIS 安装包 | ✅ | 4.77 MiB；静默安装/卸载、四项注册表键、快捷方式、生产版启动均已验证 |
| — | Edge 联调 | ⏳ | 扩展文件完整，待真实浏览器端到端 |

### 已验证的手动场景

- 桥接：401（错 Secret）/403（坏 Host）/202（正常）、CORS 预检。
- 24 MiB 下载、分片合并、SHA-256 一致、临时目录清理。
- 强杀 → 重启恢复 → 从 31.3% 续传完成。
- 分类归档（`安装包` 子目录）。
- 剪贴板提示：真实鼠标点击“用 SDM 下载”建任务。
- 404：自绘错误弹窗（HTTP_404、重试/关闭）。
- 取消任务：自绘确认框（非 MessageBox/confirm）。
- 四主题切换、持久化（`settings.theme` + localStorage）。
- 设置页分类规则、计划限速、声音、桥接、关于。
- NSIS 静默安装到 `C:\sdm-install-test`：注册表四键指向安装目录、菜单文案 Unicode 正确、开始菜单快捷方式与卸载项生成；生产版启动加载内嵌前端。
- 静默卸载：安装目录、快捷方式、卸载项与四个注册表键全部清除；`http/https` 根键与默认浏览器未被改动。

---

## 4. 架构与目录

```
.
├─ crates/sdm-engine/              # 纯 Rust 下载引擎（不依赖 Tauri）
│  ├─ src/engine.rs                # 调度、gate、ticker、restore/relocate
│  ├─ src/download.rs              # worker、Range 流、单流降级、finalize
│  ├─ src/task.rs                  # 任务状态、lane 统计、peak/avg、恢复元信息
│  ├─ src/parts.rs                 # 分片规划/扫描/合并
│  ├─ src/probe.rs                 # HEAD / Range 0-0 探测
│  ├─ src/throttle.rs              # 全局令牌桶
│  ├─ src/retry.rs                 # 指数退避 / Retry-After
│  ├─ src/hash.rs                  # SHA-256
│  └─ tests/engine_it.rs
│
├─ src-tauri/
│  ├─ src/lib.rs                   # 插件、setup、事件转发、分类归档、托盘、DWM 圆角
│  ├─ src/commands.rs              # 全部 IPC 命令、progress/prompt 窗口
│  ├─ src/store.rs                 # JSON 持久化 / 恢复计划 / DPAPI cookie
│  ├─ src/dpapi.rs                 # Windows DPAPI 加密
│  ├─ src/errors.rs                # ErrorInfo 分类
│  ├─ src/categories.rs            # 分类规则与归档移动
│  ├─ src/scheduler.rs             # 速度计划计算与 30s 循环
│  ├─ src/clipboard.rs             # 剪贴板监听 / URL 过滤
│  ├─ src/bridge/                  # axum、auth、routes
│  ├─ src/settings.rs / state.rs
│  ├─ capabilities/default.json    # main/progress/prompt 三窗口权限
│  └─ tauri.conf.json              # 无边框主窗口、NSIS 目标
│
├─ src/                            # React + TS（Vite 多入口）
│  ├─ App.tsx                      # 外壳、主题、声音、恢复横幅、自动悬浮窗
│  ├─ progress.tsx                 # 悬浮窗入口
│  ├─ prompt.tsx                   # 剪贴板 goey-toast 入口
│  ├─ components/                  # TitleBar/Rail/Hero/Composer/TaskCard/...
│  │  ├─ errors/ErrorCenter.tsx    # 错误 Modal/Banner
│  │  ├─ errors/ErrorIcons.tsx     # 17 个自绘 SVG
│  │  ├─ settings/                 # ThemePicker/Category/Schedule/Sound
│  │  ├─ Confirm.tsx               # 自绘确认框
│  │  └─ ProgressWindow.tsx
│  ├─ lib/                         # ipc/useDownloads/motion/theme/sound/window
│  └─ styles/                      # m3.css / errors.css / editors.css / prompt.css
│
├─ public/sounds/                  # complete.wav / error.wav（脚本生成）
├─ edge-extension/                 # MV3 扩展（未改动）
├─ scripts/                        # mock-range-server.mjs / gen-sounds.mjs
├─ docs/screenshots/               # M3 + v0.3 截图
├─ DESIGN.md                       # 主设计（v0.2 M3 改版）
├─ DESIGN-ENHANCEMENTS.md          # 9 项增强 + 错误/声音/主题设计
├─ README.md
└─ LICENSE                         # PolyForm Noncommercial 1.0.0
```

### 数据与配置

```
%APPDATA%\dev.shizuna.sdm\
├─ settings.json       # 设置/主题/计划/声音/bridgeSecret
├─ categories.json     # 分类规则
├─ tasks.json          # 任务索引（原子写）
├─ tasks.json.bak
```

- Cookie 不写明文：`cookie_enc` 使用 Windows DPAPI；DPAPI 失败则不持久化 Cookie。
- `tasks.json` 由后台每秒 `save_if_dirty()`；强杀最多丢约 1 秒元数据，分片文件是 offset 真相。
- 默认下载目录：`settings.defaultDir`（本机为 `I:\Download\Shizuna`，按用户环境变化）。

---

## 5. 关键实现细节（改动记录）

1. **窗口预创建**：`progress` 与 `prompt` 必须在 `setup`（主线程）预创建；从 Tauri 命令线程临时 `WebviewWindowBuilder::build` 会出现 `about:blank`（已实测）。命令里的 `ensure_*` 只作为兜底。
2. **TaskStore 竞态**：新增任务必须先 `store.insert`，再 `store.apply(engine.snapshot(id))`；否则引擎很快失败/暂停时，事件可能早于 insert 被丢弃（已修复）。
3. **剪贴板首链接**：监听循环第一次无论内容都 prime，避免吞掉启动后第一次复制的链接（已修复）。
4. **空闲 Tick**：全部完成后仍显示“1 活跃”的问题已修复：进入空闲时补发一次 0 值 Tick；Tick 频率 500ms。
5. **goey-toast 动作**：CDP 的合成 `.click()` 可能不触发 action；**用真实鼠标事件验证过可建任务**。不要在白天误判为 bug 去改库。
6. **主题切换**：主窗口写 localStorage；progress/prompt 监听 `storage` 事件同步主题。启动时 settings.theme 会覆盖 localStorage，可能有极短闪色。
7. **分类归档**：默认 `autoCategorize=true`；目标相对 `defaultDir`；归档后 `engine.relocate` 更新任务路径，`store.set_category` 记录分类。
8. **错误分类**：在 Tauri 转发器里把引擎字符串错误分类成 `ErrorInfo`；恢复失败任务时用 `seed_status` 避免启动即弹错误 Modal。
9. **无原生弹窗**：`window.confirm/alert` 已清零；自绘 ConfirmDialog 与 ErrorModal。唯一保留的系统控件是“选择文件夹”对话框（见红线约定）。
10. **主题 token**：`--progress-a/b`、`--glow-rgb`、`--card-material`、`--card-border`、`--glass-*`、`--ambient-a/b`；Ember/Frost 有独立完整色板。
11. **声音**：`public/sounds/*.wav` 由 `scripts/gen-sounds.mjs` 生成；Web Audio 优先、HTMLAudio 兜底；首次 pointerdown 解锁。
12. **图片/截图**：M3 与 v0.3 截图在 `docs/screenshots/`；设计 token 在 `design/` 仅作初版参考。

---

## 6. 已知问题 / 白天注意

- **调试版必须配合 Vite**（见 §2.2）。
- **长路径**：`LNK1104`；用短 target 或短仓库路径。
- **剪贴板提示窗**是 430×200 的透明置顶窗口：空白区域也会拦截点击；提示消失后窗口隐藏。若要更“无感”，可改成动态窗口高度或点击穿透 + 局部交互（后续优化）。
- **分类 UI**：任务卡分类徽标已补（`CategoryBadge` → `.category-badge`，数据走 `cmd_task_categories` + `sdm://categorized` 双通道）。
- **计划限速**：只做了全局时段限速；任务级“定时开始下载”未做。
- **声音**：未做听觉验收；若 WebView2 自动播放策略拦截，首次用户点击后才会解锁（接在 pointerdown）。
- **完成 Toast / Windows 原生通知**：已接入；应用内 gooey-toast + 窗口隐藏时原生通知；如需更安静的体验，可在设置里关闭。
- **Edge 扩展**：文件完整，但本轮没有在真实 Edge 中跑端到端。
- **托盘**：静态/活动双图标与 1Hz tooltip 已实现；若系统隐藏托盘图标，动效不可见属预期。
- **安装包**：已出包并通过安装/卸载验证；签名未配置（测试机安装可能出现 SmartScreen 提示）。
- **NSIS 下载**：Tauri 首次打包会访问 GitHub；本机已把 3.13 与插件缓存到 `%LOCALAPPDATA%\tauri`，换机时参考 README 的 `NSIS_PATH` 方案。
- **主题 localStorage**：本轮测试最后写入过 `frosted-zenith`；settings.theme 已重置为 `stillwater-dark`，首次启动以 settings 为准。
- **测试数据**：已清除 `tasks.json` 与下载测试文件；`categories.json` 保留默认规则。
- **当前无进程**：shizuna/Vite/8787 测试服务器均已关闭。

---

## 7. 本轮新增（Tier 2/3 + 完成通知）与剩余工作

### 已实现

- **多源并发**：`DownloadSpec.mirrors` + `TaskSnapshot.sources`；探测全部源并校验 total + 强 ETag / Last-Modified；不一致时清空镜像并温馨提示；worker 按请求轮询源，失败两次隔离 60s，自动切源；主源返回 200 时仍走单源降级。
- **动态线程**：移除了默认 active-range 抢占；扩容只 spawn 新 worker 领取空闲微块，现有连接不被打断；缩容通过 retireBudget 在 256KiB 边界回交尾段退出。相关：`download.rs` / `task.rs`。
- **CLI**：`crates/sdm-cli`，纯 std TcpStream 调回环桥，支持线程、目录、文件名、SHA-256、镜像、端口/Secret 覆盖和 `--json`。
- **完成 Toast / 原生通知**：`src/lib/notify.tsx` 统一分发；gooey-toast 含文件名/大小/打开文件/文件夹；窗口隐藏时请求通知权限并发送 Windows 通知，失败静默。
- **悬浮窗黑底修复**：进度窗改为 `transparent(false)`、窗口即卡片；移除 CSS 外层阴影/backdrop-filter；DWM 圆角。实际屏幕截图确认无半透明黑底。

### 剩余（建议顺序）

1. **Edge 实机端到端**：当前扩展文件完整，未在真实 Edge 中验证取消/恢复/Cookie。
2. **可选项**：任务级定时开始（目前只有全局时段限速）；完成 Toast 与悬浮窗位置微调（当前已把 Toast 上移到 232px）。
3. ~~`mirror_strict` 未接入引擎~~、~~TaskCard 分类徽标~~、~~连接级 abort 自动测试~~ —— 三项已于 2026-12-06 完成，见 §0.4。

---

## 8. 红线与约定（不要破坏）

- 只做 HTTP/HTTPS 直链；**禁止 m3u8/DASH 嗅探，禁止 BT/磁力/libtorrent**。
- **禁止系统原生弹窗**：MessageBox/alert/confirm 一律不得使用；错误与确认必须自绘。唯一例外：文件夹选择对话框。
- 剪贴板提示必须复用 goey-toast；不要重新引入第三方 UI 库。
- 进度/光效只动画 `transform/opacity/filter`；遵守 `prefers-reduced-motion`。
- 主题相关颜色一律走 CSS 变量；不要硬编码某个主题的颜色到组件里。
- 持久化写入保持原子替换；新增任务路径继续遵守“insert + apply(snapshot)”顺序。
- 许可证：PolyForm Noncommercial 1.0.0（源码可见、禁止商用，不是 OSI 开源）；作者 Shizuna；关于页注明 AI 参与（DeepSeek v4.1 Flash 1017）。

---

## 9. 交接检查清单

- [x] 引擎 20 项测试（11 单元 + 9 集成）、后端 12 项测试通过（2026-12-06 复跑，`test` profile）
- [x] 前端 `npm run build` 通过
- [x] 调试应用 + 三窗口加载（main / progress / prompt）
- [x] 强杀恢复、断点续传
- [x] 剪贴板提示 + goey 动作真实点击
- [x] 自动分类归档
- [x] 404 错误弹窗 / 自绘确认框
- [x] 四主题切换与持久化
- [x] 声音文件生成、开关/试听 UI
- [x] `window.confirm/alert` 清零；无 m3u8/BT 依赖
- [x] 多源并发（双源实测 + 降级测试）
- [x] 动态线程移除默认抢占（扩容不碰旧连接）
- [x] CLI 实测投递
- [x] 连接级 abort 自动测试（`shrinking_threads_mid_download_retires_workers_without_losing_bytes`）
- [x] 完成 Toast / 原生通知（gooey + Windows + 静默回退）
- [x] 悬浮窗不透明卡片，黑底已修复
- [x] 托盘动效与 tooltip
- [x] NSIS 出包、静默安装/卸载、右键菜单、sdm://、生产版启动
- [ ] Edge 实机端到端

---

## 10. 交接时的环境状态

- 应用、Vite、8787 mock 服务器均已关闭；`C:\sdm-install-test` 测试安装已卸载清理。
- `tasks.json` 已清空；`settings.theme` 重置为 `stillwater-dark`；`categories.json` 保留默认规则。
- 截图在 `docs/screenshots/`（`m3-*` 与 `v03-*`）。
- 安装包：`release\Shizuna-Setup-0.1.0-x64.exe`（4.77 MiB，副本）；构建输出在 `C:\sdm-target\release\bundle\nsis\`。
- NSIS 工具链已缓存到 `%LOCALAPPDATA%\tauri`（`NSIS-3.13` + `NSIS-plugins/nsis_tauri_utils-0.6.1`），重复打包无需联网。
- 构建缓存可用 `C:/sdm-target` 快速增量编译；默认 `target/` 因长路径可能链接失败。
- `Cargo.toml` 的 release 保留 thin LTO，仅对 `shizuna` 包使用 16 个 codegen units，兼顾体积与打包耗时。
- 当前目录不是 git 仓库；建议先提交基线，再开始 Tier 2。
