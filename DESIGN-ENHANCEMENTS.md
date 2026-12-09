# SDM v0.3 功能增强设计（HTTP/HTTPS 直链）

> 范围红线：只处理 HTTP/HTTPS 直链下载。
> **不做** m3u8/DASH/视频流嗅探；**不引入** libtorrent、BT、磁力、yt-dlp、ffmpeg 等重型引擎。
> **不使用** 系统原生弹窗（MessageBox / alert / confirm）；错误与确认全部使用自研组件与 SVG 图标。
>
> 交付节奏：先确认本设计，再按「基础层 → 第一梯队 → 第二梯队 → 第三梯队」写代码。

> **实现状态（v0.3 · 第一梯队 + 基础层，已完成并实测）**
>
> - ✅ TaskStore（JSON 原子写 + `tasks.json.bak` + 分片 manifest 思路）；Cookie 使用 Windows DPAPI 加密。
> - ✅ 崩溃恢复：强杀后重启 → 未完成任务转 `paused` → 顶部“恢复全部” → 从断点续传（实测从 31.3% 继续，未重下）。
> - ✅ 剪贴板监听：Rust 700ms 轮询、URL/后缀/关键词过滤、去重冷却；独立透明 `prompt` 窗口 + goey-toast；点击动作已用真实鼠标验证可建任务。
> - ✅ 智能分类：内置规则、规则编辑器（后缀 chips/目标目录/启用/测试/保存）、完成后自动移动；实测 `setup.exe → 安装包/setup.exe`。
> - ✅ 计划限速：24h 时间轴编辑器、跨午夜窗口、回退限速、Rust 30s 调度 + 设置变更即时生效（单元测试覆盖跨日/跨午夜）。
> - ✅ 结构化错误：HTTP/IO 分类、自绘 SVG 图标、错误 Modal + Banner、自绘 ConfirmDialog；全仓库无 `window.confirm/alert`。
> - ✅ 声音：自托管 `complete.wav` / `error.wav`，总开关 + 完成/中断独立开关 + 音量 + 试听；事件去抖已在 App 层接入。
> - ✅ 主题：Stillwater 深/浅 + 极夜星火 + 无垠白霜；四选一预览、Framer 径向擦除、CSS 颜色过渡、持久化到设置。
> - ✅ 波形：引擎 500ms Tick，前端 120 点平滑曲线；SHA-256 输入框已加入 Composer。
> - ✅ 多源并发：探测 total + 强 ETag/Last-Modified；不一致降级单源；worker 按请求轮换源、失败隔离切源；双源与降级集成测试通过。
> - ✅ 动态线程：默认移除扩容抢占；新 worker 只领空闲微块，旧连接不打断；缩容在 256KiB 边界回交尾段退出。
> - ✅ CLI：`crates/sdm-cli`，std TcpStream 调本地桥；支持线程/目录/文件名/SHA-256/镜像/端口/Secret/JSON。
> - ✅ 完成 Toast / 原生通知：gooey-toast（文件名/大小/打开文件/文件夹）+ 窗口隐藏时原生通知 + 失败静默回退。
> - ✅ 悬浮窗黑底修复：窗口改为不透明卡片、DWM 圆角，移除外层阴影/backdrop-filter。
>
> 剩余：托盘动效、Edge 实机端到端、NSIS 安装包；可选任务级定时开始、`mirror_strict` 接入、连接级 abort 自动测试、TaskCard 分类徽标、完成 Toast 与悬浮窗层级微调。
> 目录选择器保留系统文件夹对话框（唯一例外，见 §9.3）。

---

## 1. 当前实现与差距

| 能力 | 现状 | 本次要做 |
|---|---|---|
| 多段下载 / 暂停续传 | ✅ 已实现 | 保持 |
| 动态线程 1–32 | ✅ 已有队列 + retire + split | 改为“增线程不打断连接”的微块模型；补测试 |
| 线程级累计量 / 峰值 / 平均 | ✅ 已实现 | 扩展到镜像/分类/校验场景 |
| SHA-256 | ✅ 引擎可算 | 添加任务面板填 Hash；匹配/失败脉冲与错误弹窗 |
| 速度波形 | ✅ 1 Hz / 约 48 点 | 改为 500 ms / 120 点 + 平滑水波曲线 |
| Toast | ⚠️ 目前是自研 M3 轻提示，尚未接入 goey-toast | 安装 goey-toast，统一完成/剪贴板/错误提示 |
| 持久化 / 崩溃恢复 | ❌ 仅内存 | 新增 TaskStore + 分片 manifest |
| 智能分类 / 计划限速 / 剪贴板 / 镜像 / CLI | ❌ | 本次新增 |

---

## 2. 数据与持久化设计

### 2.1 选型：JSON + 分片 manifest（推荐）

- 不引入 SQLite 原生编译依赖，保持轻量；任务量级（数百条）用 JSON 足够。
- 原子写：`tasks.json.tmp` → `fsync` → `rename`；保留 `tasks.json.bak`。
- 每个任务的分片 offset 以 **part 文件本身**为真相；manifest 只记 total/etag/chunkSize/sources。
- 抽象 `TaskStore` trait，后续可替换 SQLite，不影响引擎/UI。

目录：

```
%APPDATA%/dev.shizuna.sdm/
├─ settings.json          # 设置 + 主题 + 声音 + 计划
├─ categories.json        # 分类规则
├─ tasks.json             # 任务索引 + 状态 + 统计
├─ tasks.json.bak
└─ parts/                 # 或跟随目标目录（当前实现：目标文件旁 .xxx.sdm-part/）
   └─ <taskId>/manifest.json + part-*.part
```

### 2.2 TaskRecord（tasks.json 每条）

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | string | UUID |
| `schemaVersion` | int | 迁移用 |
| `url` | string | 主 URL |
| `sources` | SourceSpec[] | 主 + 备用镜像 |
| `filename` / `finalPath` / `partDir` | string | 最终名、落盘路径、临时目录 |
| `threads` | u8 | 1–32 |
| `status` | enum | scheduled / queued / probing / downloading / paused / merging / verifying / completed / failed / cancelled |
| `totalBytes` / `receivedBytes` | u64 | 进度 |
| `etag` / `lastModified` | string? | 续传/镜像一致性 |
| `expectedSha256` / `actualSha256` | string? | 校验 |
| `sourceKind` | enum | ui / bridge / cli / clipboard / tray / deeplink |
| `categoryId` | string? | 自动归档结果 |
| `createdAt` / `startedAt` / `completedAt` | i64 | 毫秒 |
| `scheduledAt` | i64? | 定时开始 |
| `error` | ErrorInfo? | 结构化错误 |
| `retryCount` | u32 | 自动重试计数 |
| `lanes` | LaneRecord[] | 每线程累计字节、active |
| `sourcesState` | SourceState[] | 每个源的健康/贡献字节 |
| `verifyProgress` | u8 | 0–100（哈希扫描） |
| `headers` | Secrets? | cookie/referer/UA（见 §9 安全） |

`SourceSpec { url, role: primary|mirror }`；
`LaneRecord { index, totalBytes, active }`；
`SourceState { url, healthy, failures, rangeOk, totalBytes, etag, bytesFetched, lastError? }`。

### 2.3 分类规则（categories.json）

```jsonc
{
  "schemaVersion": 1,
  "rules": [
    {
      "id": "archives",
      "name": "压缩包",
      "extensions": ["zip", "rar", "7z", "tar", "gz"],
      "target": "压缩包",            // 相对默认目录，或绝对路径
      "color": "#FFB86B",
      "priority": 10,
      "enabled": true,
      "builtin": true
    }
  ]
}
```

### 2.4 计划（settings.json）

```jsonc
"speedSchedule": {
  "enabled": true,
  "fallbackLimitBps": 2097152,
  "windows": [
    { "id": "night", "days": [1,2,3,4,5,6,7],
      "start": "02:00", "end": "08:00", "limitBps": 0 }
  ]
}
```

`days` 1=周一…7=周日；`start > end` 表示跨午夜；匹配规则取最后一条命中。

### 2.5 崩溃恢复

- 状态变化（add/pause/resume/cancel/completed/failed）立即持久化；下载中每 1 s 节流写一次。
- 启动时：读取 tasks.json → 将 `probing/downloading/merging/verifying` 一律改为 `paused`；
- 校验 partDir/manifest；分片文件缺失 → `PARTS_MISSING`；
- UI 顶部出现 `RecoveryBanner`：“发现 N 个未完成任务 · 恢复全部 / 忽略”。
- 用户点击恢复 → 批量 `resume`；引擎扫描分片文件续传，不重下。
- 退出/托盘退出前：暂停活跃任务并 flush。

---

## 3. 九项功能架构

### 3.1 剪贴板智能监听

**后端**
- 新增 `clipboard.rs`：Tokio 任务 700 ms 轮询（仅在总开关开启时）；`tauri-plugin-clipboard-manager` Rust API 读取文本。
- 去重：对文本做 SHA-1 摘要，保留 `lastSeenHash` + 8 秒冷却；启动时先记录当前剪贴板，不提示旧内容。
- URL 过滤（只 http/https）：
  - 拒绝 `magnet:`、`m3u8`、`mpd`、`blob:`、`data:`、`ftp:`；
  - 优先通过：路径末段有下载常见后缀（zip/rar/7z/exe/msi/apk/dmg/iso/pdf/docx/mp4/mp3…）；
  - 次优先：query 含 `download`、`filename=`、`response-content-disposition`、`attachment`；
  - 普通网页（无后缀、无下载特征、以 `/` 结尾）不提示；
  - 已存在同 URL 的任务 / 冷却中 → 跳过。
- 事件：`sdm://clipboard-candidate` 携带 `{url, host, filenameHint}`；不直接建任务。

**前端/窗口**
- 主窗口可见：在右下角用 **goey-toast** 弹一条带“下载 / 忽略”动作的提示，不抢焦点。
- 主窗口隐藏到托盘：goey-toast 在主窗口里不可见，因此新增 **prompt 窗口**：
  - 独立 `WebviewWindow` label `clipboard`，透明、置顶、跳过任务栏、无焦点、右下角；
  - 加载 `prompt.html`，挂载 `GooeyToaster`，只渲染一条提示；8 s 自动关闭；
  - 点击“下载” → 调用 `cmd_enqueue_clipboard`，关闭窗口；不打开主窗口。
- 设置页新增 “剪贴板监听” 面板：总开关、仅识别文件后缀、后缀列表、提示冷却、在悬浮窗/主窗口提示的选择。
- 组件：`ClipboardSettings`、`ClipboardPromptWindow`、`ClipboardToast`。
- 失败：剪贴板不可读 → `CLIPBOARD_UNAVAILABLE` 警告（不弹原生死框）。

### 3.2 智能分类与自动归档

**后端**
- `categories.rs`：按扩展名（小写、最后一段）匹配，规则按 `priority` 排序，首条命中；路径安全清洗（禁止 `..`、绝对路径逃逸、Windows 保留名）。
- 触发时机：合并完成、SHA 校验通过后。`finalPath` 移动到 `defaultDir/<target>/`；同名冲突用 `name (1).ext`。
- 移动：先 `rename`（同卷）；跨卷失败则 copy + fsync + delete；失败 → `CATEGORY_MOVE_FAILED`，文件保持原位，UI 提供“重试归档/修改规则”。
- 更新 TaskRecord：`categoryId`、`finalPath`、事件推送。
- 关闭自动分类时保留规则供手动使用。

**前端**
- `CategoryRulesEditor`（设置页）：现代化规则卡片，颜色圆点、名称、扩展名 chips（可增删）、目标目录、启用开关、优先级拖动、规则测试（输入文件名 → 预览归类）。
- 任务卡：`CategoryBadge` 显示分类与归档路径；右键/操作菜单“重新归档”。

### 3.3 崩溃恢复

见 §2.5。新增：
- 命令：`cmd_get_recovery_summary`、`cmd_resume_recovered`。
- 组件：`RecoveryBanner`（M3 毛玻璃条，顶部滑动入场）、列表页“恢复全部”按钮。
- 状态：`recovered` 标记（本次启动从磁盘恢复），完成后 toast 提示恢复结果。
- 错误：分片缺失 → `PARTS_MISSING`，提供“从头重下”。

### 3.4 定时限速与计划任务

**限速**
- `scheduler.rs` 每 30 s 与设置变更时计算当前有效限速：
  - 命中窗口 → 该窗口 `limitBps`；无命中 → `fallbackLimitBps`；
  - 变化时调用现有 `TokenBucket::set_rate`，无需重启任务。
- UI：24 小时时间轴，彩色区间条；显示“当前 2 MB/s · 下一变更 08:00”。

**定时开始**
- 新增 `TaskStatus::Scheduled` 与 `scheduledAt`；supervisor 在该时间前 `sleep`，到点转 Queued。
- 添加面板高级项“定时开始”；任务卡显示倒计时/计划时间；过滤“等待”包含 Scheduled。
- 与暂停/取消正交：取消可取消计划；暂停不影响计划时间。

### 3.5 动态线程（重点，单独说明）

目标：8 → 32 时“立即 spawn 新连接”，且**不中断已有连接**；32 → 4 时多余连接**下完当前微块后优雅退出**。

实现模型（不写代码，只给结构）：

1. **微块队列**：文件切成 1–8 MiB 的 micro-chunk（首选 `clamp(total/(N0*16), 1, 8MiB)`），每块独占一个 part 文件。队列初始有 ≥16×N0 个块，保证扩线程时有大量“未被认领”的块。
2. **Worker 生命周期**：`idle → claim → streaming → (完成/退休) → idle`。每个 worker 有稳定 `lane` 编号，累计字节持续写入 `LaneRecord`。
3. **扩容 8→32**：
   - 只 spawn 新 worker；新 worker 立即从队列认领空闲块，**不给旧 worker 发送任何停止/取消信号**，旧 HTTP 连接照常读完自己的块。
   - 队列为空（极端：块数少于线程数）时，默认让新 worker 等待下一个完成的块；可选的“偷尾巴”策略仅在剩余量 > 2×MIN_SPLIT 时，由某个 worker 在 256 KiB 边界把自己的剩余区间切成两块，**只结束自己这条连接**，新 worker 接尾块。该策略默认关闭，避免违反“不中断”。
4. **缩容 32→4**：
   - 设置 `retireBudget = 28`；每个多余 worker 在 256 KiB 写边界检查预算，完成当前微块（或当前 256 KiB 切片）后，把剩余区间回收到队列，关闭连接并退出。
   - 不 abort 线程、不在读到一半时强杀；正在写入的字节先 flush 再退出。
5. **UI**：拖动滑块 → `cmd_set_task_threads` 只改 target，不暂停任务；任务卡 `threads` 与 `activeWorkers` 分开显示；线程明细立即新增/减少。
6. **测试**：测试服务器记录每个 Range 请求的开始/关闭；断言扩容期间旧请求不被 abort、缩容只关闭 delta 个连接、最终字节与 SHA 正确。

当前引擎已有队列、retire、split 机制；本次把 chunk 调小、移除默认抢占、补“连接未被打断”的集成测试即可。

### 3.6 多源并发（重点，单独说明）

目标：主 URL + 最多 7 个镜像，Range 分散拉取，最终合并。

1. **探测与一致性**：
   - 每个源做 HEAD / `Range: bytes=0-0`，记录 total、Accept-Ranges、ETag、Last-Modified、最终重定向 URL。
   - 必须 total 相同且都支持 Range；否则该源不可用。
   - 一致性：所有源都有强 ETag 且相等 → 兼容；否则所有源 Last-Modified 相等 → 兼容；否则默认 **降级单源** 并发 `MIRROR_MISMATCH` 警告。用户可在设置开启“宽松模式：仅校验总大小”（默认关）。
   - 任一源 200 响应（不支持 Range）→ 该源移出；若主源如此 → 整个任务单线程。
2. **调度**：
   - 每个未认领 chunk 带 `preferredSource`（按健康源轮询/最少在途分配）。
   - worker 请求失败（网络/403/404/超时）→ 该源短时降级 60 s，chunk 换源重试；连续失败的源隔离。
   - 所有源失败 → `ALL_SOURCES_FAILED`，保留分片供“重试”。
3. **合并/校验**：与现有单源一致；最终 SHA 是最终仲裁。若用户填了 expected SHA 且不匹配 → `HASH_MISMATCH`，不归档。
4. **数据/UI**：
   - TaskRecord `sources[]` 与 `sourcesState[]`；`SourceState.bytesFetched` 展示每个源贡献量。
   - Composer “备用链接”折叠区：多条 URL、增删、探测结果（大小/ETag/Range/健康点）。
   - 任务卡 “3 源” 胶囊；展开看每源贡献与健康状态；降级时显示警告 Banner。
5. **限制**：仅 http/https；最多 8 个源；去重域名；不允许镜像 URL 指向非 http(s)。

### 3.7 实时网速波形

- 引擎 Tick 从 1 s 改为 **500 ms**；前端保留 120 点（60 s）。
- `TideChart`：SVG 平滑曲线（Catmull-Rom → Bezier），渐变面积填充，水波辉光；无活动时保留静态曲线，不循环。
- 视觉：主题色 `--progress-a/b` 与 `--glow-rgb`；峰值线/当前点。
- 性能：仅更新 `d` 属性，500 ms 一次；`prefers-reduced-motion` 关闭末端光点脉冲。
- 同时保留峰值/平均/会话流量数字。

### 3.8 自动 SHA-256

- Composer 高级项“Hash 校验（可选）”：64 位 hex 校验；设置默认“完成后自动计算”。
- 引擎已实现；新增 `verifyProgress`（按读取字节 0–100），UI 显示“校验中”细水流光。
- 匹配：完成卡绿脉冲一次 + 指纹 chip；不匹配：`HASH_MISMATCH`、红边呼吸、错误 Modal（重试/打开文件夹/关闭）。
- CLI `--sha256`；镜像任务最终以 SHA 仲裁。
- 大文件超过设置上限时标注“未校验”，不阻塞完成。

### 3.9 极客 CLI

- 新增 workspace crate `crates/sdm-cli`（二进制 `sdm-cli`），只依赖 `reqwest`/`serde`/`clap` 级别。
- 用法：
  ```powershell
  sdm-cli "https://example.com/a.zip" -t 32 -o "D:\Downloads"
  sdm-cli "https://example.com/a.iso" --mirror "https://mirror/a.iso" --sha256 <hex>
  ```
- 默认从 `%APPDATA%/dev.shizuna.sdm/settings.json` 读取端口与 Secret；允许 `--port` / `--secret` 覆盖。
- 调 `POST /v1/enqueue`，扩展 body：`saveDir`、`threads`、`sources`、`expectedSha256`、`scheduledAt`。
- 输出任务 id；退出码：0 成功接收、2 本地桥不可达、3 Secret 错误、4 参数错误。`--json` 便于脚本。
- 不新增 UI；设置页桥接卡片附一行 CLI 示例与“复制”。

---

## 4. 全局错误系统（无原生弹窗）

### 4.1 结构化错误

```ts
interface ErrorInfo {
  code: ErrorCode;
  message: string;         // 已本地化，面向用户
  detail?: string;         // 原始信息，不含 Secret/Cookie
  httpStatus?: number;
  retryable: boolean;
  actions: ("retry" | "changePath" | "openFolder" | "details" | "close" | "retryArchive")[];
}
```

Rust 在 `TaskSnapshot.error` 与事件 `sdm://error` 中下发。UI 以 `code` 选图标/级别/操作；文案不依赖 raw error。

### 4.2 错误码映射表

| code | 触发 | 文案 | 图标 | 级别 | 操作 | 可重试 |
|---|---|---|---|---|---|---|
| `NET_TIMEOUT` | 连接/读超时 | 连接超时，水流被截断 | `WaveTimeout` | error | 重试 / 关闭 | ✓ |
| `NET_UNREACHABLE` | DNS/拒绝连接 | 无法连接到服务器 | `SignalLost` | error | 重试 / 关闭 | ✓ |
| `NET_TLS` | 证书/TLS | 安全连接失败 | `ShieldCrack` | error | 重试 / 关闭 | ✓ |
| `NET_RESET` | 连接重置 | 连接被中断 | `BrokenDrop` | error | 重试 | ✓ |
| `HTTP_401` | 401 | 需要登录或凭证失效 | `LockCurrent` | error | 重新获取链接 / 关闭 | ✗ |
| `HTTP_403` | 403 | 服务器拒绝访问 | `LockCurrent` | error | 关闭 / 重试 | ✗ |
| `HTTP_404` | 404 | 文件不存在 | `DropletBroken` | error | 关闭 / 重试 | ✗ |
| `HTTP_410` | 410 | 文件已被移除 | `DropletBroken` | error | 关闭 | ✗ |
| `HTTP_416` | Range 越界 | 分段越界，需要重新探测 | `RangeRipple` | warning | 自动重探 | ✓ |
| `HTTP_429` | 429 | 请求过于频繁 | `HourglassRipple` | warning | 等待后重试 | ✓ |
| `HTTP_5XX` | 500/502/503/504 | 服务器暂时不可用 | `ValveClosed` | error | 重试 | ✓ |
| `DISK_FULL` | OS 112 / StorageFull | 磁盘空间不足 | `VesselOverflow` | error | 更换保存路径 / 关闭 | 处理后 |
| `DISK_PERMISSION` | 拒绝访问 | 没有写入权限 | `FolderLocked` | error | 更换路径 / 关闭 | ✗ |
| `DISK_IO` | 写入/flush 失败 | 写入文件失败 | `VesselLeak` | error | 重试 / 更换路径 | ✓ |
| `PATH_INVALID` | 路径非法 | 保存路径无效 | `SignpostBroken` | error | 更换路径 | ✗ |
| `FILE_LOCKED` | 文件占用/重命名失败 | 文件正被其他程序占用 | `LockCurrent` | warning | 重试 / 关闭 | ✓ |
| `HASH_MISMATCH` | SHA 不符 | SHA-256 校验失败 | `FingerprintCrack` | error | 重新下载 / 打开文件夹 / 关闭 | ✓ |
| `HASH_FAILED` | 读取校验失败 | 无法完成校验 | `FingerprintCrack` | warning | 重试校验 / 关闭 | ✓ |
| `RANGE_UNSUPPORTED` | 200 响应 Range | 服务器不支持分段，已切换单线程 | `SingleStream` | warning | 知道了 | ✗ |
| `MIRROR_MISMATCH` | 源大小/校验不一致 | 镜像文件不一致，已改用单源 | `MirrorSplit` | warning | 知道了 | ✗ |
| `ALL_SOURCES_FAILED` | 所有源失败 | 所有下载源均不可用 | `MirrorSplit` | error | 重试 / 关闭 | ✓ |
| `CATEGORY_MOVE_FAILED` | 归档移动失败 | 自动归档失败，文件仍在原目录 | `FolderLocked` | warning | 重试归档 / 更改规则 / 关闭 | ✓ |
| `SCHEDULE_INVALID` | 计划配置非法 | 计划时间段无效 | `HourglassRipple` | warning | 修改 | ✗ |
| `CLIPBOARD_UNAVAILABLE` | 剪贴板不可读 | 无法读取剪贴板 | `BrokenDrop` | warning | 打开设置 / 关闭 | ✗ |
| `PARTS_MISSING` | 恢复时缺少分片 | 临时分片缺失，需要重新下载 | `VesselLeak` | warning | 重新下载 / 关闭 | ✓ |
| `TASK_NOT_FOUND` / `INVALID_URL` / `INVALID_THREADS` | 命令参数 | 参数无效 | `GenericWarning` | error | 关闭 | ✗ |
| `UNKNOWN` | 兜底 | 发生未知错误 | `RippleQuestion` | error | 重试 / 详情 / 关闭 | ✓ |

> 扩展的 401（Secret 错误）不进入应用错误中心：badge 短暂显示后静默回退浏览器下载。

### 4.3 Rust 分类规则

- `reqwest::Error`：`is_timeout` → `NET_TIMEOUT`；`is_connect` → `NET_UNREACHABLE`；TLS 关键字/`is_request` 细分；其余 `NET_RESET`。
- HTTP 状态码映射到上表；保留 `httpStatus`。
- `std::io::Error`：
  - Windows raw OS error `112`（磁盘满）、`5`（拒绝访问）、`32`（共享冲突）、`183`（已存在）；
  - `ErrorKind::WriteZero` / `UnexpectedEof` → `DISK_IO`；
  - `StorageFull` 若当前 Rust 稳定版本可用则优先使用。
- 引擎内部：SHA 不符、Range 越界、镜像不一致、分片缺失分别映射。
- 禁止把 Secret/Cookie 写入 `detail`。

### 4.4 自绘 SVG 图标（Shizuna 水流语汇）

统一 24×24、stroke 1.6、圆头端点、`currentColor`，不出现 emoji：

| 图标 | 语义 | 画面 |
|---|---|---|
| `DropletBroken` | 404 / 丢失 | 断裂的水珠 + 两滴分离 |
| `VesselOverflow` | 磁盘满 | 容器水面溢出边缘 |
| `VesselLeak` | 写入失败/分片缺失 | 容器底部裂缝漏水 |
| `LockCurrent` | 401/403/占用 | 锁梁是一道水波 |
| `WaveTimeout` | 超时 | 水流在沙漏处断开 |
| `ValveClosed` | 5xx | 阀门挡住水滴 |
| `SignalLost` | 网络不可达 | 三道波纹被斜线切断 |
| `MirrorSplit` | 镜像/多源 | 两条对称水流分叉 |
| `FingerprintCrack` | 哈希失败 | 指纹中间有裂缝 |
| `FolderLocked` | 权限/归档失败 | 文件夹带锁与涟漪 |
| `ShieldCrack` | TLS | 盾牌裂纹 |
| `HourglassRipple` | 429/计划 | 沙漏 + 同心涟漪 |
| `RangeRipple` | 416 | 区间被水波截断 |
| `SignpostBroken` | 路径非法 | 折断的路标滴着水 |
| `SingleStream` | 单线程 | 一条粗水流 |
| `GenericWarning` | 参数/兜底 | 圆形水波中的感叹 |
| `RippleQuestion` | 未知 | 问号由涟漪构成 |

### 4.5 前端错误组件

- `ErrorCenter`（Context + 队列）：去重同任务同码；决定 Modal 还是 Banner。
- `ErrorModal`：毛玻璃（backdrop-blur 18–24px）、`--error` 微光边框、wobbly/snappy 弹簧入场退出、图标 + 文案 + 详情展开 + 操作按钮。
- `ErrorBanner`：顶部滑入；用于 warning（Range 降级、镜像降级、归档失败）。
- `ConfirmDialog`：替换当前所有 `window.confirm`（取消任务/删除分片、重置 Secret、清空历史）；同样使用自绘图标与弹簧。
- `ErrorToast`：非阻塞错误用 goey-toast（带图标与动作）。
- 全局审计：移除 `window.confirm` / `alert` / `confirm(`；CI 增加 grep 检查。

> 文件/文件夹选择器：为路径选择保留系统目录选择器（前序需求明确要求原生文件夹对话框）；其余弹窗一律自研。若确认要连目录选择也自绘，需要额外做一个目录浏览器，工作量较大（见 §10）。

---

## 5. 声音提示系统

### 5.1 音频文件（自托管、无外部版权）

- `public/sounds/complete.wav`：约 0.55 s，两声上行（C6→E6），软起音 + 快速衰减，清脆开朗，音量归一化到 -12 LUFS 左右。
- `public/sounds/error.wav`：约 0.4 s，两声下行低频（A3→E3），短促低沉。
- 由 `scripts/gen-sounds.mjs` 程序化生成 16-bit PCM WAV；不依赖网络与第三方素材。
- 构建后随 `public/` 打包，用 `/sounds/complete.wav` 访问。

### 5.2 触发时机

| 事件 | 是否播放 | 说明 |
|---|---|---|
| 任务首次进入 `completed` | 完成音 | 每次完成一次；与绿色脉冲同步（0 ms） |
| 任务首次进入 `failed`（非用户取消/暂停） | 中断音 | 每次失败一次；400 ms 内多次失败只播一次 |
| `cancelled` / `paused` / 用户取消 | 不播 | 避免误报 |
| 启动时恢复的 paused 任务 | 不播 | 不把历史状态当新事件 |
| Range 降级 / 镜像降级 / 归档失败 warning | 不播 | 仅视觉提示 |
| 校验中 → 校验失败 | 播中断音 | 归入 failed 转换 |
| 设置“试听” | 播对应音 | 用于试听与解锁 AudioContext |

### 5.3 播放

- 优先 Web Audio：首次用户交互（pointerdown）解锁 `AudioContext`，预取并 `decodeAudioData` 两份 WAV；播放时 `resume()`（若被挂起）。
- 回退 HTMLAudioElement；解码/播放失败静默记录，不弹错误。
- 设置：总开关、完成音、中断音、音量（0–100）、试听按钮；后续可加“自定义文件”。
- 窗口隐藏到托盘时仍可播放（WebView 仍存活）。

---

## 6. 多主题系统

### 6.1 主题 ID 与迁移

| id | 名称 | 模式 |
|---|---|---|
| `stillwater-dark` | 静水深流 · 深色 | dark |
| `stillwater-light` | 静水深流 · 浅色 | light |
| `midnight-ember` | 极夜星火 | dark |
| `frosted-zenith` | 无垠白霜 | light |

- 现有 localStorage 的 `dark/light` 迁移到 `stillwater-dark/light`。
- 主题持久化到 settings（`theme` 字段）+ localStorage 预渲染，避免闪白。
- 所有窗口（主/悬浮/剪贴板提示）读取同一主题。
- 主题切换：Framer Motion 全屏径向擦除（0.55 s）+ 全局 CSS 颜色过渡（0.38 s，临时 class）；`prefers-reduced-motion` 下即时切换。

### 6.2 主题 token 契约（新增变量）

```css
--progress-a, --progress-b   /* 进度渐变 */
--glow-rgb                   /* 进度/完成辉光 rgb 分量 */
--card-material              /* 卡片背景（渐变/玻璃） */
--card-border
--glass-tint, --glass-blur
--ambient-a, --ambient-b
```

### 6.3 极夜星火（Midnight Ember）

```css
:root[data-theme="midnight-ember"] {
  color-scheme: dark;

  --primary: #ff7a45;        --on-primary: #2a0b02;
  --primary-container: #4a1b0c; --on-primary-container: #ffd9c9;
  --secondary: #e0b29a;      --on-secondary: #3a1b10;
  --secondary-container: #4a2a20; --on-secondary-container: #ffdccb;
  --tertiary: #ffc46b;       --on-tertiary: #3a2600;
  --tertiary-container: #4a3410; --on-tertiary-container: #ffe4b0;

  --error: #ff6b6b;          --on-error: #450000;
  --error-container: #6a1010; --on-error-container: #ffdad6;
  --success: #8fe3b0;        --on-success: #00391f;
  --warn: #ffc46b;

  --surface: #0a0a0c;        --surface-dim: #070708;
  --surface-bright: #2a2a30;
  --surface-container-lowest: #070708;
  --surface-container-low: #111114;
  --surface-container: #17171b;
  --surface-container-high: #1f1f24;
  --surface-container-highest: #292930;

  --on-surface: #f3edea;     --on-surface-variant: #c7bbb5;
  --outline: #8c807a;        --outline-variant: #4a403c;
  --inverse-surface: #f3edea; --inverse-on-surface: #1a1210;
  --scrim: rgba(0, 0, 0, 0.68);

  --elev-1: 0 1px 2px rgba(0,0,0,.42), 0 2px 8px rgba(0,0,0,.28);
  --elev-2: 0 6px 18px rgba(0,0,0,.48);
  --elev-3: 0 28px 70px -20px rgba(0,0,0,.85);

  --progress-a: #7a1e0a;
  --progress-b: #ff5722;
  --glow-rgb: 255, 87, 34;
  --card-material: linear-gradient(180deg, rgba(255,122,69,.055), rgba(255,122,69,0) 46%), rgba(17,17,20,.9);
  --card-border: rgba(255, 87, 34, 0.16);
  --glass-tint: rgba(17, 17, 20, 0.72);
  --glass-blur: 18px;
  --ambient-a: #ff5722;
  --ambient-b: #ffb86b;
}
```

材质：卡片磨砂深灰 + 暖色描边；进度条橙红渐变、炽热辉光；错误色偏红橙但仍可区分。

### 6.4 无垠白霜（Frosted Zenith）

```css
:root[data-theme="frosted-zenith"] {
  color-scheme: light;

  --primary: #5b8def;        --on-primary: #ffffff;
  --primary-container: #dce6ff; --on-primary-container: #0b1b4d;
  --secondary: #7c8aa8;      --on-secondary: #ffffff;
  --secondary-container: #e4eaf5; --on-secondary-container: #1b2438;
  --tertiary: #8b7cf6;       --on-tertiary: #ffffff;
  --tertiary-container: #eae3ff; --on-tertiary-container: #241a59;

  --error: #d92d20;          --on-error: #ffffff;
  --error-container: #ffe4e1; --on-error-container: #5b0b06;
  --success: #2e8b6a;        --on-success: #ffffff;
  --warn: #a6791b;

  --surface: #f8fafd;        --surface-dim: #e6ecf5;
  --surface-bright: #ffffff;
  --surface-container-lowest: #ffffff;
  --surface-container-low: #f2f6fb;
  --surface-container: #ecf1f8;
  --surface-container-high: #e4ebf4;
  --surface-container-highest: #dce4f0;

  --on-surface: #111827;     --on-surface-variant: #5a6678;
  --outline: #a9b4c4;        --outline-variant: #d5dde8;
  --inverse-surface: #1b2433; --inverse-on-surface: #f5f8fc;
  --scrim: rgba(24, 36, 56, 0.24);

  --elev-1: 0 1px 2px rgba(46,64,90,.08), 0 4px 14px rgba(46,64,90,.06);
  --elev-2: 0 8px 26px rgba(46,64,90,.12);
  --elev-3: 0 30px 80px -30px rgba(46,64,90,.30);

  --progress-a: #c9e6ff;
  --progress-b: #5b8def;
  --glow-rgb: 150, 196, 255;
  --card-material: linear-gradient(180deg, rgba(255,255,255,.92), rgba(255,255,255,.66));
  --card-border: rgba(169, 180, 196, 0.55);
  --glass-tint: rgba(255, 255, 255, 0.62);
  --glass-blur: 22px;
  --ambient-a: #9cc8ff;
  --ambient-b: #d9c9ff;
}
```

材质：亮色毛玻璃、极轻阴影、冷白/冰蓝辉光；进度条呼吸光只跟随速度，不做常驻循环。

### 6.5 主题选择器

- 设置页 `ThemePicker`：三张/四张预览卡（迷你标题栏、卡片、进度条），显示主题名、模式、色板；点击即应用；选中环用 Framer `layoutId` 滑动。
- 顶部/导航 rail 的主题按钮循环四个主题或打开选择器（保留快速切换）。
- 切换时：
  1. 立即写入 settings/localStorage；
  2. `ThemeTransition` 覆盖层径向扩散（新主题 primary 色）；
  3. 临时 class `theme-transition` 让 CSS 颜色/阴影过渡 380 ms；
  4. 所有窗口通过事件同步（`sdm://theme` 或 localStorage storage 事件）。
- 组件适配清单：按钮/卡片/Toast/错误弹窗/进度条/Tide 波形/悬浮窗/设置/rail/标题栏/滚动条/选区。

---

## 7. 前端组件清单（新增/修改）

| 功能 | 新组件 | 修改 |
|---|---|---|
| 剪贴板 | `ClipboardSettings`, `ClipboardPromptWindow`, `prompt.html` | `SettingsDialog`、`Toaster` |
| 分类 | `CategoryRulesEditor`, `CategoryBadge` | `SettingsDialog`、`TaskCard` |
| 恢复 | `RecoveryBanner` | `App`、列表头部 |
| 计划 | `ScheduleEditor`, `TimeWindowBar` | `SettingsDialog`、`Composer`（定时开始） |
| 动态线程 | 线程明细已有 | `TaskCard`（active/target 区分）、`Composer` 滑块 |
| 多源 | `MirrorEditor`, `SourceHealthList` | `Composer`、`TaskCard`、`AddTask` |
| 波形 | `TideChart`（替换 sparkline） | `TidePanel` |
| SHA | `HashField`, `VerifyProgress` | `Composer`、`TaskCard` |
| CLI | `CliHelpCard` | `BridgePanel`/设置 |
| 错误 | `ErrorCenter`, `ErrorModal`, `ErrorBanner`, `ConfirmDialog`, `icons/ErrorIcons.tsx` | 全局、`TaskCard`、`SettingsDialog` |
| 声音 | `SoundSettings`, `useSound` | `SettingsDialog`、事件层 |
| 主题 | `ThemePicker`, `ThemeTransition` | 全局 token、`Rail`、`SettingsDialog` |
| Toast | `GooeyToaster` 统一 | 完成/剪贴板/错误 |

> goey-toast 目前尚未安装（现有为自研 M3 提示）。本次会安装 `goey-toast@0.6` + `sonner`，用 CSS 变量映射当前主题，并统一 `notifyDownloadComplete`、剪贴板提示与错误 toast。

---

## 8. 实施顺序与测试

### 8.1 顺序

0. **基础层**：TaskStore/持久化、ErrorInfo + 自定义错误组件、替换 window.confirm、goey-toast、主题 token 重构 + ThemePicker、声音文件与设置。
1. **第一梯队**：崩溃恢复 → 剪贴板监听 → 智能分类 → 定时限速/计划。
2. **第二梯队**：动态线程微块重构 + 测试 → 多源并发。
3. **第三梯队**：速度波形升级 → Hash UI → CLI。

### 8.2 测试矩阵

- 单元：URL 过滤（普通网页/下载/伪后缀/m3u8 拒绝）、分类匹配与路径安全、计划时间段（跨午夜/跨日）、JSON 原子读写/迁移、错误映射、音频触发状态机。
- 集成：崩溃恢复（写 part + 重启模拟）、续传、镜像一致性/降级、动态扩容不断连接（服务器记录 abort）、扩容/缩容后的字节与 SHA。
- UI/E2E：自定义错误 Modal（无原生弹窗）、主题切换截图/回归、声音试听、CLI 命令、剪贴板提示（主窗可见/隐藏两种）。
- 审计：全仓库 grep `window.confirm|window.alert|confirm\(`；确认无 m3u8/BT 依赖。

---

## 9. 风险与待确认

1. **持久化选型**：推荐 JSON + part manifest（轻量、够用）；若你希望历史任务上万条，再上 SQLite。
2. **认证 Cookie 持久化**：恢复登录下载需要 cookie。推荐 Windows DPAPI 加密保存；否则只在内存保存，重启后需重新投递。
3. **目录选择器例外**：错误/确认绝不用原生弹窗；但“选择文件夹”建议保留系统目录选择器（前序需求要求原生对话框）。若必须全自绘，需要额外做目录浏览器。
4. **镜像一致性严格度**：默认要求 total 相同 + 强 ETag 或 Last-Modified 一致；否则降级单源。是否允许“仅校验总大小”的宽松模式。
5. **goey-toast**：将作为新的统一 toast 层；现有自研 M3 提示保留用于内联/错误 Banner。
6. **剪贴板提示窗口**：主窗口隐藏时使用独立透明 prompt 窗口（保证右下角可见且不抢焦点）；是否接受多一个 Webview 窗口。
7. **主题范围**：4 个选项（Stillwater 深/浅 + Ember + Frost），还是把 Stillwater 的深浅合并为一个主题下的模式切换。

---

## 10. 确认后开始

如果上述方向确认，我将按 §8.1 的顺序实现，先交付基础层 + 第一梯队，并在每一梯队完成后给出可运行验证与截图。
