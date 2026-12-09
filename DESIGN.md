# Shizuna Download Manager · 设计文档 v0.2

> 静水流深。下载如水流入容器：进度是水流，完成是水面归于平静。
>
> 本文最初是第 0 阶段交付物；阶段 1–4 已实现。2026-12-05 按反馈将视觉升级为
> **Material Design 3**、主窗口改为**无边框**，并新增 **IDM 式独立下载悬浮窗** 与
> **线程级下载量 / 峰值 / 平均速度**。详见 §0.6；§4 的旧线框与光效 token 仅作初版记录。

---

## 0.6 v0.2 · Material 3 / 无边框 / 独立下载窗（已实现）

### 视觉

采用 M3 色调角色，仍以青玉水流为种子色：

| 角色 | 深色 | 浅色 |
|---|---|---|
| primary | `#6FD8CF` | `#006A63` |
| primary-container | `#00504A` | `#74F8EC` |
| secondary-container | `#324B48` | `#CCE8E3` |
| tertiary | `#A9C7E8` | `#3B6478` |
| surface | `#0D1412` | `#F4FBF8` |
| surface-container-low / high | `#151D1A` / `#232B28` | `#EEF5F2` / `#E2E9E6` |
| on-surface / variant | `#DDE4E1` / `#BFC9C6` | `#171D1B` / `#3F4947` |
| outline / variant | `#899391` / `#3F4947` | `#6F7977` / `#BEC9C6` |

- 形状：卡片 28px、面板 20px、输入框 28px、控件/胶囊 999px。
- 材质：tonal surface + 1px outline-variant + 低层阴影；背景两道静态色斑（primary/tertiary），不使用循环动画。
- 字体：Segoe UI Variable / Noto Sans SC；Hero 使用 38–54px 渐变字（on-surface → primary → tertiary）。
- 组件：导航 rail（带共享 layout pill）、Tide 速度环、Composer 搜索栏、线程 Popover、M3 Slider、Switch、Segmented、Dialog、Chip、Icon Button。
- 深浅主题切换持久化到 localStorage；`prefers-reduced-motion` 关闭所有循环光效与过渡。

### 无边框窗口

- `decorations: false`；自绘标题栏（`data-tauri-drag-region`，双击最大化）。
- 八向 `resize-handle`（5px / 角落 12px）调用 `startResizeDragging`。
- Windows 11 通过 `DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND)` 设置圆角。
- 启动时按主显示器工作区自适应尺寸：`width = clamp(92% 屏宽, 980, 1180)`，`height = clamp(88% 屏高, 620, 760)`。
- 权限：`core:window:allow-{minimize,toggle-maximize,close,hide,show,set-focus,start-dragging,start-resize-dragging,set-size,is-visible}`。

### 独立下载悬浮窗（IDM 式）

- 独立 `WebviewWindow` label `progress`，加载 `progress.html`（Vite 多入口）。
- **必须在 `setup` 主线程预创建**：在 Tauri 命令线程里临时 `WebviewWindowBuilder::build` 会得到 `about:blank`（已实测）。
- 配置：无边框、透明、置顶、跳过任务栏、不可缩放；位于主显示器右下角；默认隐藏，任务开始时自动显示（设置项 `progressWindow`，默认开）。
- 内容：最多 5 个活动任务的文件名、速度、迷你进度、连接数、已下载量、剩余时间、百分比；底部聚合速度与全局峰值；点击行回到主窗口并选中该任务。
- 高度随行数通过 `setSize(LogicalSize)` 自动调整；标题栏可拖拽；提供放大/隐藏按钮。

### 线程级统计

引擎 `TaskSnapshot` 新增：

```rust
pub struct SegmentView {
    pub index: u32,           // 稳定线程号
    pub start: u64,
    pub end: u64,
    pub received: u64,        // 当前区间
    pub total_received: u64,  // 本线程累计下载量
    pub active: bool,
}
pub peak_speed_bps: u64,
pub avg_speed_bps: u64,
```

- 每个 worker 启动时 `claim_lane()` 分配稳定线程号；写入字节时累加到 `LaneState.total`；退出时标记 inactive。完成/暂停后仍保留各线程累计量。
- 任务峰值取 250ms 瞬时速度的最大值；平均 = 累计字节 / 活跃下载时长（排除暂停）。
- 全局 `Tick` 增加 `peakSpeedBps` / `avgSpeedBps`；活动时 1 Hz 推送，进入空闲时补发一次 0 值，解决“完成后仍显示活跃”的问题。
- UI：任务卡显示「当前 / 峰值 / 平均 / 剩余 / 连接」+ 可换行的线程明细胶囊（`#1 3.0 MB` …）；Tide 面板显示全局峰值/平均；悬浮窗显示任务速度与连接数。

### 前端结构（阶段 3–4 实际实现）

```
src/
├─ App.tsx                    # 外壳、筛选、自动悬浮窗、设置
├─ progress.tsx               # 悬浮窗入口
├─ components/
│  ├─ TitleBar / ResizeHandles / Rail / Logo
│  ├─ Hero / SpeedGauge / Composer / EmptyState
│  ├─ TaskList / TaskCard / TidePanel / BridgePanel / QuotePanel
│  ├─ SettingsDialog / ProgressWindow
│  └─ IconButton
├─ lib/{ipc,useDownloads,motion,window,format}.ts
└─ styles/m3.css              # M3 token + 全部组件样式
```

界面截图：`docs/screenshots/m3-dark-active.png`、`m3-light-completed.png`、`m3-progress-window.png`、`m3-settings.png`。

---
## 0. 关键工程决策（请先拍板）

### 0.1 下载引擎：为什么不能直接用 async_downloader / fast-down

| 库 | 实际语义（已核实） | 是否满足需求 |
|---|---|---|
| `async_downloader 0.1.0` | `Threads::Fixed(n)` 控制的是 **Tokio runtime worker 线程数**；`max_concurrent` 控制同时下载数。单个文件是 **一条流式连接**（支持 Range 续传，但不是多段并发）。 | ❌ 不满足“单任务 1–32 线程、立即 N 段并发” |
| `fast-down 7.0.x` | 公开 API `download_multi(DownloadOptions { concurrent, download_chunks, ... })` 是 **一次性管道**，返回 `DownloadResult` 事件流；`handle::SharedHandle` 只是 `join` 包装。没有 pause/resume 控制句柄，无法读取/调整已有分段，也没有逐任务速度接口。 | ❌ 不满足“暂停/恢复即时响应、线程数可调立即生效、分段状态推送” |

需求里写了“若线程语义不满足则降级为 fast-down”。实测 fast-down 7 满足“多连接 + 续传”，但它的公开接口缺少**控制面**。因此本设计采用：

> **自研分段引擎 `sdm-engine`（reqwest + tokio）**，语义对齐 fast-down：默认多连接、Range 分片、断点续传、工作窃取式取块；但额外暴露 pause / resume / set_threads / 逐段状态 / 令牌桶限速。
> 引擎完全独立于 Tauri（只依赖 `tokio`、`reqwest`、`serde`），`EngineApi` trait 隔离，若日后 fast-down 提供控制句柄，可在不动 UI 的前提下替换后端。

这不是引入重型依赖，反而减少两个不稳定依赖（`async_downloader` 为 2026-06 发布的 0.1.0，下载量 31）。如果你坚持“必须名为 fast-down”，我可以做一个 `FastDownBackend` 适配层，但会牺牲暂停即时性与分段可视化，不建议。

### 0.2 Edge 扩展的 Cookie 权限（Chrome 平台的硬约束）

`chrome.cookies.getAll({ url })` 需要**该站点**的 host 权限。仅声明 `http://127.0.0.1/*` 时，读不到第三方站点的 Cookie，“需登录下载”会失效。方案：

- `host_permissions` 仍只有 `http://127.0.0.1/*`（不声明全站，符合要求）；
- 增加 `optional_host_permissions: ["*://*/*"]`，仅在用户在 Options 打开“携带 Cookie”时通过 `chrome.permissions.request()` 显式授权；
- 未授权时扩展仍可接管，只是不带 Cookie，并在 badge 上不做提示（静默，不打断）。

### 0.3 光效实现方式（性能约束下的折中）

- 不用 `box-shadow` 逐帧动画（会重绘）；用**独立的模糊光层**：`filter: blur()` 取 4 档（4/9/14/20px），只动画 `opacity` 与 `transform: scale()`；速度每 250ms 更新一次，符合“4px~20px 辉光强度随速度映射”。
- 底部流动光带用 `transform: translateX` + `linear-gradient` 的遮罩循环；暂停即 `opacity: 0`。
- 全局氛围光只改 `transform` 与 `opacity`，默认关闭。

### 0.4 Windows 通知点击行为

`tauri-plugin-notification` 在 Windows 上不暴露 toast 点击回调。MVP 采用**焦点启发式**：发送通知时记录 `pendingSelectTaskId`；用户在 90s 内激活窗口则自动选中该任务。文档如实标注为 best-effort，后续可用 WinRT COM 激活器增强。

### 0.5 其他默认决策

| 项 | 决策 |
|---|---|
| 许可证 | **PolyForm Noncommercial 1.0.0**（源码可见、禁止商业使用；不是 OSI 开源协议），见 §8 |
| 默认线程 | 8；>16 显示“激进模式”提示；硬限 1–32（Rust 侧二次校验） |
| 默认并发任务 | 3 |
| 默认端口 | `7845`（占用时顺延，最多 10 次，并持久化实际端口） |
| 主题 | 跟随系统；深色为默认设计基准 |
| 哈希 | 完成后异步计算 SHA-256，默认开启，>4GB 默认跳过（可在设置强制） |

---

## 1. 项目结构

```
shizuna-download-manager/
├─ package.json
├─ vite.config.ts
├─ tsconfig.json
├─ tsconfig.node.json
├─ index.html
├─ LICENSE                     # PolyForm Noncommercial 1.0.0
├─ README.md
├─ DESIGN.md                   # 本文
│
├─ src/                        # React + TS 前端
│  ├─ main.tsx
│  ├─ App.tsx
│  ├─ motion.ts                # 弹簧预设 + variants（见 §4.2）
│  ├─ styles/
│  │  ├─ tokens.css            # 颜色/圆角/材质变量（见 §4.3）
│  │  ├─ glow.css              # 光效 token 与关键帧（见 §4.4）
│  │  └─ global.css
│  ├─ lib/
│  │  ├─ ipc.ts                # invoke 的类型化封装
│  │  ├─ events.ts             # listen('sdm://…')
│  │  ├─ notify.ts             # notifyDownloadComplete() 统一分发
│  │  ├─ format.ts             # bytes / speed / ETA / 文件名截断
│  │  ├─ recommend.ts          # Flow Advisor 规则（与 Rust 同规则）
│  │  └─ motionGate.ts         # useCalm()：reduced-motion + 无活动判定
│  ├─ store/
│  │  ├─ tasks.ts              # zustand：任务表、筛选、选中
│  │  ├─ settings.ts
│  │  └─ ui.ts                 # 面板开合、Tide 折叠
│  ├─ components/
│  │  ├─ TitleBar.tsx          # 应用内顶栏（保留原生窗口边框）
│  │  ├─ Waterline.tsx         # 签名“水位线”
│  │  ├─ FilterTabs.tsx
│  │  ├─ TaskList.tsx
│  │  ├─ TaskCard.tsx
│  │  ├─ ProgressBar.tsx       # scaleX 弹簧 + 光层
│  │  ├─ StatusGlyph.tsx       # 三态图标 spring 交叉淡入
│  │  ├─ AddTaskPanel.tsx      # gentle 展开的底部面板
│  │  ├─ ThreadSlider.tsx      # 1–32 滑块 + 建议标记 + 激进提示
│  │  ├─ SpeedDock.tsx         # 创意功能 1：Tide 速度潮汐舱
│  │  ├─ Fingerprint.tsx       # 创意功能 3：文件指纹
│  │  ├─ EmptyState.tsx
│  │  ├─ SettingsSheet.tsx
│  │  ├─ AboutPage.tsx
│  │  └─ Toaster.tsx           # GooeyToaster + 完成 toast
│  └─ types.ts                 # 与 Rust serde 对齐的 DTO
│
├─ src-tauri/
│  ├─ Cargo.toml
│  ├─ build.rs
│  ├─ tauri.conf.json
│  ├─ capabilities/
│  │  └─ default.json          # 含 "notification:default"
│  ├─ icons/                   # 应用图标 + 托盘 idle/active
│  ├─ installer-hooks.nsh      # NSIS：http/https “用 SDM 下载”上下文菜单
│  └─ src/
│     ├─ main.rs
│     ├─ lib.rs                # Builder、插件、托盘、单实例、深链
│     ├─ state.rs              # AppState
│     ├─ commands.rs           # 全部 #[tauri::command]
│     ├─ settings.rs           # 持久化（原子写）
│     ├─ bridge/
│     │  ├─ mod.rs             # axum server 生命周期
│     │  ├─ auth.rs            # secret / Host / Origin
│     │  └─ routes.rs          # ping / enqueue
│     ├─ engine/
│     │  ├─ mod.rs             # EngineHandle / EngineApi
│     │  ├─ types.rs           # TaskSnapshot / EngineEvent
│     │  ├─ task.rs            # 任务状态机、worker 池
│     │  ├─ chunk.rs           # 分块规划、续传扫描、合并
│     │  ├─ probe.rs           # HEAD / Range 0-0 探测
│     │  ├─ throttle.rs        # 全局令牌桶
│     │  ├─ retry.rs           # 指数退避 + Retry-After
│     │  ├─ hash.rs            # SHA-256（spawn_blocking）
│     │  ├─ persist.rs         # tasks.json 恢复
│     │  └─ util.rs            # 文件名清洗、域名提取
│     ├─ tray.rs               # 菜单、动效图标、tooltip
│     ├─ notify.rs             # Rust 侧完成通知（窗口隐藏时）
│     └─ deep_link.rs          # argv / sdm:// 解析
│
└─ edge-extension/             # MV3，隐形桥梁
   ├─ manifest.json
   ├─ background.js
   ├─ options.html
   ├─ options.css
   ├─ options.js
   └─ icons/16.png 32.png 48.png 128.png
```

**分层规则**：`engine` 不依赖 `tauri`；`bridge` 只调用 `EngineHandle`；`commands` 只做参数校验与 DTO 映射；前端只通过 IPC/Event 通信，绝不同步等待下载。

---

## 2. 下载引擎 Rust 接口定义

### 2.1 领域类型（`engine/types.rs`）

```rust
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type TaskId = String; // uuid v4

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Queued,      // 等待并发许可
    Probing,     // HEAD / Range 探测
    Downloading,
    Paused,
    Merging,
    Verifying,   // SHA-256
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskSource { Ui, BrowserBridge, Tray, DeepLink }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadSpec {
    pub url: String,
    pub filename: Option<String>,   // 建议名；实际名由 Content-Disposition/URL 决定
    pub save_dir: PathBuf,
    pub threads: u8,                // 1..=32
    pub cookie: Option<String>,     // 浏览器桥接注入，仅内存 + tasks.json 持久化
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    pub expected_sha256: Option<String>,
    pub source: TaskSource,
}

/// 单个活跃分段的 UI 视图（最多 32 个；完成后清空）
#[derive(Debug, Clone, Serialize)]
pub struct SegmentView {
    pub index: u32,
    pub start: u64,
    pub end: u64,        // inclusive
    pub received: u64,
    pub active: bool,
}

/// 前端唯一消费的完整快照。4 Hz 推送。
#[derive(Debug, Clone, Serialize)]
pub struct TaskSnapshot {
    pub id: TaskId,
    pub url: String,
    pub filename: String,
    pub save_path: String,
    pub domain: String,
    pub content_type: Option<String>,
    pub total_bytes: Option<u64>,
    pub received_bytes: u64,
    pub speed_bps: u64,
    pub eta_secs: Option<u64>,
    pub threads: u8,               // 配置值
    pub active_workers: u8,        // 实际在跑的连接数
    pub parts: u32,                // 当前临时区间片数（合并前）
    pub status: TaskStatus,
    pub supports_range: Option<bool>,
    pub error: Option<String>,
    pub sha256: Option<String>,
    pub sha256_skipped: bool,
    pub segments: Vec<SegmentView>,
    pub created_at_ms: i64,
    pub completed_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbeResult {
    pub final_url: String,
    pub filename: String,
    pub total_bytes: Option<u64>,
    pub supports_range: bool,
    pub content_type: Option<String>,
    pub recommended_threads: u8,
    pub warning: Option<String>,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    TaskUpserted(TaskSnapshot),
    TaskRemoved(TaskId),
    Completed(TaskSnapshot),       // 用于通知/toast，仅一次
    Warning { id: TaskId, message: String }, // 如“服务器不支持 Range”
    Tick { aggregate_speed_bps: u64, active: u32, queued: u32, received_today: u64 },
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("threads must be within 1..=32")] InvalidThreads,
    #[error("task not found")] NotFound,
    #[error("task is not resumable")] NotResumable,
    #[error("http: {0}")] Http(String),
    #[error("io: {0}")] Io(#[from] std::io::Error),
    #[error("cancelled")] Cancelled,
}
```

### 2.2 控制器（`engine/mod.rs`）

```rust
pub struct EngineConfig {
    pub max_concurrent: usize,        // 默认 3
    pub default_threads: u8,          // 默认 8
    pub global_limit_bps: Option<u64>,// None = 不限速
    pub user_agent: String,
    pub hash_after_complete: bool,
    pub hash_size_limit: u64,         // 默认 4 GiB
}

pub struct EngineHandle { /* Arc<EngineInner> */ }

impl EngineHandle {
    /// 创建一个多线程 Tokio 运行时（独立于 Tauri 主线程），并启动 4 Hz ticker。
    pub fn new(cfg: EngineConfig, tx: mpsc::UnboundedSender<EngineEvent>) -> anyhow::Result<Self>;

    /// 立即返回；探测、排队、分段全部在后台进行。
    pub fn add(&self, spec: DownloadSpec) -> TaskId;
    pub fn add_many(&self, specs: Vec<DownloadSpec>) -> Vec<TaskId>;

    pub fn pause(&self, id: &str) -> Result<(), EngineError>;
    pub fn resume(&self, id: &str) -> Result<(), EngineError>;
    pub fn cancel(&self, id: &str, delete_parts: bool) -> Result<(), EngineError>;

    /// 运行中修改线程数：立即生效。增大→立即补 worker 并偷取剩余块；
    /// 减小→多余 worker 完成当前块后退出。1..=32 否则 InvalidThreads。
    pub fn set_threads(&self, id: &str, threads: u8) -> Result<(), EngineError>;

    pub fn set_global_limit(&self, bps: Option<u64>);
    pub fn set_max_concurrent(&self, n: usize);

    pub fn snapshot(&self, id: &str) -> Option<TaskSnapshot>;
    pub fn snapshots(&self) -> Vec<TaskSnapshot>;

    /// 应用重启后恢复：未完成任务一律以 Paused 恢复，临时分块保留。
    pub fn restore(&self, saved: Vec<PersistedTask>);
    pub fn shutdown(&self);
}
```

**控制面语义**

| 操作 | 响应时间 | 保证 |
|---|---|---|
| `pause` | ≤ 1 个 64 KiB 读周期 | 断开所有连接；已完成分块保留；`speed=0`；光效熄灭 |
| `resume` | 立即 | 扫描分块目录，只请求缺失字节（`Range: start+len-end`），不重下 |
| `cancel` | 立即 | 取消 token；可选删除 `*.sdm-part/`；UI 播放退出动画后移除 |
| `set_threads` | ≤ 512 KiB 读周期 | 有空闲块→新 worker 直接领取；无空闲块→切走最慢连接的尾部；减少→多余 worker 交回剩余区间后退出 |
| 任务并发 | 排队 | 信号量/门闸，超出的任务 `Queued`，不占连接 |

### 2.3 分块与断点（`engine/chunk.rs`）

设计要点：**一个区间片 = 一个临时文件**，文件名携带起始偏移，文件长度即已下载量；崩溃后扫描目录即可重建进度，无需日志。

```rust
/// 目录布局（保存在目标文件旁）：
/// Movies/Show.S01E01.mkv
/// Movies/.Show.S01E01.mkv.sdm-part/
///   manifest.json              # { total, etag, supports_range, final_name }
///   part-0000000000000000.part # 起始 0，长度 = 已写入字节数
///   part-0000000008388608.part # 起始 8 MiB（动态切分后可能出现相邻/碎片区间）
pub struct RangePart {
    pub start: u64,
    pub end: u64,      // exclusive，规划时的上界
    pub written: u64,  // = 文件长度
}

pub struct PartSet {
    pub total: u64,
    pub threads: u8,
    pub parts: Vec<RangePart>,
}

impl PartSet {
    /// 初次规划：每 worker 约 8 片，片长 clamp(total/(threads*8), 1 MiB, 32 MiB)。
    /// total 已知且支持 Range 时，worker 数就是 threads，立即全开，无渐进增连。
    pub fn plan(total: u64, threads: u8) -> Self;
    /// 续传：扫描 part-*.part，得到已覆盖区间与空洞；只补空洞。
    pub fn scan(part_dir: &Path, total: u64) -> io::Result<Self>;
    /// 暂停/线程减少：把某 worker 的剩余区间交回队列。
    pub fn requeue_tail(&mut self, from: u64, end: u64);
    /// 合并：按 start 排序并断言连续覆盖 [0,total)，顺序追加到 {final}.part 后 rename。
    pub fn merge(part_dir: &Path, final_path: &Path) -> io::Result<()>;
}
```

- **worker 工作方式**：领取一个 `RangePart` → 打开 `part-{start:x}.part` 追加 → 请求
  `Range: bytes={start+written}-{end-1}` → 以 512 KiB 为片流式写入；每片之间检查
  取消 / 退休 / 抢占旗标。
- **运行时增减线程（即时）**：
  - 增加：新 worker 先尝试领取队列中未开始的片；若队列为空，则对**剩余量最大且 ≥4 MiB** 的活动区间做一次切分——把该区间当前游标处到 `end` 登记为新片，新 worker 立刻开连接；原 worker 在下一个 512 KiB 边界收尾。
  - 减少：被裁掉的 worker 在下一个 512 KiB 边界停止，把剩余区间登记回队列后退出。已写字节保留。
  - 所以“立即生效”的上界是 **512 KiB 的读取延迟**，而不是等整段完成。
- **暂停**：取消 token；所有 worker 在 ≤512 KiB 内退出；文件长度保留；速度归零。
- **恢复**：`PartSet::scan` 得到空洞（例如 0–3 MiB 已有、3–8 MiB 缺），只对空洞发 Range。
- **完成**：断言覆盖 `[0,total)` → 顺序拼接为 `{final}.part` → 同盘 `rename`（原子）→ 删除分块目录 → `Verifying`。
- **服务器忽略 Range（返回 200）**：丢弃分块，降级单流直写 `{final}.sdm-download`，`supports_range=false`，并发强制为 1，派发 `Warning`。
- **磁盘**：临时体积 ≈ 文件大小；合并时额外占用一份最终大小，完成后释放。低磁盘空间在探测后即预检并失败，不留半成品。

### 2.4 探测（`engine/probe.rs`）

```
HEAD url
  ├─ 200/206 → size=Content-Length, range=Accept-Ranges:bytes
  ├─ 405/501 → GET Range: bytes=0-0
  └─ 其它 → GET Range: bytes=0-0
GET Range: bytes=0-0
  ├─ 206 → total = Content-Range "/N", range=true
  ├─ 200 → total = Content-Length, range=false
  └─ 416 → total = Content-Range "*/N", 若 total>0 视为已完成
```

- 跟随重定向（reqwest 默认 10 次）；`Referrer-Policy` 不处理，直接带扩展给的 Referer。
- 文件名优先级：`Content-Disposition` → URL path 最后一段 → `download-{unix_ms}`；经 `util::sanitize_filename` 清洗。
- 只对 1 字节发起 Range，不预读正文。

### 2.5 限速与重试

```rust
// throttle.rs —— 全局共享，字节级
pub struct TokenBucket { /* capacity = max(64 KiB, bps/4) */ }
impl TokenBucket {
    pub async fn acquire(&self, n: u64);         // 不限速时直接返回
    pub fn set_rate(&self, bps: Option<u64>);    // 运行时修改
}

// retry.rs
pub fn backoff(attempt: u32) -> Duration;        // 400ms * 2^attempt + 0..250ms jitter, cap 15s
pub fn retry_after(headers: &HeaderMap) -> Option<Duration>; // 上限 30s
```

- 每个块最多 5 次重试；429/503 优先 `Retry-After`。
- 连接中断 → 从 `start+part_len` 继续（保证不重复写）。
- `pause` 与重试等待通过 `tokio::select!` 响应取消，不阻塞其它任务。

### 2.6 速度与事件

- ticker 250ms 一次：`speed = EMA((received-last)/dt, 0.35)`；仅当任务活跃或有终态变化时推 `TaskUpserted`。
- 全局 `Tick` 1 Hz（有活动时）；无活动不推送，前端不启动任何常驻动画。
- 终态事件立即发送：`Completed` 携带最终快照（含 sha256、size）。
- 所有事件经 `mpsc` → Tauri 转发线程 `app.emit("sdm://task", snap)`。引擎线程永不做 UI 等待。

### 2.7 测试

- `chunk::plan` 边界（0 字节、<chunk_size、除不尽、32 线程）；
- 续传：构造部分 part 文件，断言请求区间正确；
- 令牌桶：时间虚拟化下速率误差 < 10%；
- 文件名清洗（Windows 保留字、路径穿越 `../`、超长）；
- 集成：axum 本地静态服务器（支持/不支持 Range 两个端点）跑完整任务，验证暂停→恢复字节数不倒退、SHA-256 正确、降级单线程。

---

## 3. Tauri 命令清单与 axum 路由

### 3.1 命令（`commands.rs`）

所有命令 `async`、返回 `Result<T, CommandError>`；`CommandError { code, message }`。

| 命令 | 入参 | 返回 | 说明 |
|---|---|---|---|
| `cmd_list_tasks` | — | `TaskSnapshot[]` | 启动时全量；之后靠事件 |
| `cmd_add_task` | `{ url, saveDir, threads, filename? }` | `TaskId` | 立即返回 |
| `cmd_probe_url` | `{ url }` | `ProbeResult` | 添加面板 500ms 防抖调用 |
| `cmd_pause_task` | `{ id }` | `null` | |
| `cmd_resume_task` | `{ id }` | `null` | |
| `cmd_cancel_task` | `{ id, deleteParts }` | `null` | |
| `cmd_set_task_threads` | `{ id, threads }` | `null` | 1–32，Rust 校验 |
| `cmd_pause_all` / `cmd_resume_all` | — | `null` | 托盘复用 |
| `cmd_open_file` | `{ id }` | `null` | opener 插件 |
| `cmd_reveal_file` | `{ id }` | `null` | 资源管理器选中 |
| `cmd_get_settings` | — | `Settings` | secret 以掩码返回，另带 `secretSet` |
| `cmd_update_settings` | `Partial<Settings>` | `Settings` | 变更限速/并发立即应用 |
| `cmd_get_bridge_info` | — | `{ port, running, secretMasked }` | |
| `cmd_reveal_secret` | — | `string` | 显式点击“显示”才返回明文 |
| `cmd_regenerate_secret` | — | `string` | 使旧扩展配置失效 |
| `cmd_get_about` | — | `{ version, author, license, aiCredit }` | 关于页 |
| `cmd_clipboard_url` | — | `string?` | 托盘“粘贴并下载”/添加面板粘贴 |

IPC DTO 使用 `camelCase`（`#[serde(rename_all = "camelCase")]`），与 TS 一一对应。

### 3.2 事件

| 事件名 | 载荷 | 频率 |
|---|---|---|
| `sdm://task` | `TaskSnapshot` | 4 Hz/活跃任务 |
| `sdm://task-removed` | `{ id }` | 取消/清理 |
| `sdm://completed` | `TaskSnapshot` | 一次 |
| `sdm://tick` | `{ aggregateSpeedBps, active, queued, receivedToday }` | 1 Hz（有活动） |
| `sdm://notice` | `{ level, message, taskId? }` | 降级/端口冲突等 |
| `sdm://open-url` | `{ url }` | 深链/单实例参数 |

### 3.3 axum 路由（`bridge/routes.rs`）

```text
GET  /v1/ping      → 200 {"pong":true,"app":"shizuna","version":"0.1.0"}   // 无 secret 也可测连通
                   → 401 {"error":"bad_secret"}                              // 带了 secret 但错误
OPTIONS /v1/enqueue→ 204 + CORS
POST /v1/enqueue   → 202 {"id":"<taskId>"}
                   → 400 invalid_url / invalid_filename
                   → 401 bad_secret
                   → 403 bad_host / bad_origin
                   → 413 payload_too_large（>64 KiB）
```

**申请体**

```json
{
  "url": "https://example.com/file.zip",
  "filename": "file.zip",
  "referer": "https://example.com/page",
  "cookie": "session=…; token=…",
  "userAgent": "Mozilla/5.0 …",
  "secret": "…"
}
```

`secret` 同时接受 body 字段与 `X-SDM-Secret` 头，优先头。

**安全中间件（顺序）**

1. **Host 校验**：仅接受 `127.0.0.1:<port>` / `localhost:<port>` / `[::1]:<port>`；否则 403（防 DNS rebinding）。
2. **Origin 校验**：无 Origin（curl/扩展某些版本）放行；`chrome-extension://*` 放行；`http(s)://127.0.0.1|localhost` 放行；其余 403。此处是对需求“Origin 必须为 127.0.0.1”的工程化放宽，否则扩展无法调用（扩展 Origin 为 `chrome-extension://<id>`）。
3. **secret 常量时间比较**（长度不同直接 false）。
4. URL 只允许 `http/https`；拒绝内网？**不拒绝**（用户可能下载局域网文件），但扩展默认只投递 http/https 公网/内网均可。
5. 文件名清洗；body 64 KiB 上限；`Cache-Control: no-store`。
6. 日志脱敏：secret 与 cookie 永不写入日志、错误响应与崩溃报告；错误信息只保留状态码与 URL 主机名。

**CORS**：动态回显允许来源；`Vary: Origin`；允许头 `content-type, x-sdm-secret`；最大缓存 10 分钟。

**生命周期**：应用启动时读取/生成 secret，绑定 `127.0.0.1:port`（冲突顺延），失败时 `sdm://notice` 提示，UI 设置页显示实际端口。退出时 `axum::serve(...).with_graceful_shutdown(...)`。

### 3.4 capabilities/default.json（片段）

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "SDM main window",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "core:window:allow-start-dragging",
    "core:window:allow-minimize",
    "core:window:allow-close",
    "notification:default",
    "dialog:default",
    "opener:default",
    "autostart:default",
    "clipboard-manager:default",
    "deep-link:default"
  ]
}
```

### 3.5 托盘 / 单实例 / 深链

- 托盘菜单：显示主窗口 · 新建下载 · 从剪贴板下载 · 暂停全部 · 开始全部 · 退出。
- tooltip 1 Hz 更新（有活动时）：`Shizuna · 3 个下载中 · 12.4 MB/s`。
- 活动时托盘图标在 `tray-idle.png` / `tray-active.png`（多一个 2px 小点）之间 1.2s 交替；无活动停在 idle。
- 关闭窗口 → `hide()`，仅 `退出` 真正退出；退出前把活跃任务置为 Paused 并持久化。
- `tauri-plugin-single-instance` 注册在首位：第二实例把 argv 中的 http(s) URL 发给主实例并聚焦。
- 深链 `sdm://add?url=…`；安装器注册 `Shizuna.Url` ProgID，并在 http/https 的 `shell` 下添加“用 Shizuna 下载”**上下文菜单**（不劫持默认浏览器）。

---

## 4. 前端设计

### 4.1 线框

**主窗口（1080×720，最小 900×600）**

```
┌────────────────────────────────────────────────────────────────────────┐
│  ◇ shizuna            [全部 6] [下载中 3] [等待 1] [完成 2] [失败 0]   ⚙  │
│  ──────────────── 水位线 · 活跃任务总体进度 · 2px ────────────────────  │
│                                                                        │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │  ⬢  big-bundle.zip                         12.4 MB/s    00:42    │  │
│  │     files.example.com · 324.1 MB · 8 线程 · 8 连接 · Range ✓        │  │
│  │     ████████████████████████████████████░░░░░░  62%              │  │
│  │     ⏸  📂  ✕                                         （hover 出现）│  │
│  └──────────────────────────────────────────────────────────────────┘  │
│                                                                        │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │  ⬢  album.flac            ✓ 完成   ·  指纹 9f3a…c21e     [打开]  │  │
│  └──────────────────────────────────────────────────────────────────┘  │
│                                                                        │
│  ╭ Tide ─────────────────────────────────────────────────────────────╮  │
│  │  〜 18.2 MB/s   今日 4.2 GB   活跃 3    [限速 不限 ▾]        ⌃    │  │
│  │  ▁▂▄▆▅▇▆▅▄▃▅▆▇▆▅▄▃▂▁▂▃▅  （60s sparkline，活动时才绘制）          │  │
│  ╰───────────────────────────────────────────────────────────────────╯  │
│                                                          ＋ 新任务     │
└────────────────────────────────────────────────────────────────────────┘
```

**添加面板（底部 gentle 展开，720px 居中，打开时顶部径向光晕 ≤600ms 淡出）**

```
┌─ 新下载 ───────────────────────────────────────────────── ✕ ─┐
│  URL  [ https://…                                   ] [粘贴]  │
│  ↳ 探测：big-bundle.zip · 324.1 MB · 支持 Range · 建议 12 线程 │
│                                                              │
│  保存到  [ C:\Users\you\Downloads\Shizuna          ] [选择]   │
│                                                              │
│  线程  ──────●────────────────────────  8                    │
│        静水 1      平衡 8       疾流 16      激进 32          │
│        ⚠ 超过 16 线程易触发服务器限流（仍然允许）              │
│                                                              │
│  [ ] 完成后计算 SHA-256                                       │
│                                            [取消]  [开始下载] │
└──────────────────────────────────────────────────────────────┘
```

**设置（右侧 420px Sheet，分组折叠）**

```
下载   默认线程 / 最大并发 / 全局限速 / 默认目录 / 完成哈希
系统   开机自启 / 关闭驻留托盘 / 完成通知
外观   主题 / 氛围光 / 动效诊断（当前是否 reduced-motion）
桥接   端口 7845 · 运行中 · Secret •••••• [显示][复制][重置]
关于   v0.1.0 · 作者 Shizuna · PolyForm NC · AI 参与声明
```

**任务卡片层级**：`surface-1` 卡片 → hover 抬升 1px（transform）→ 选中 1px accent 内描边；信息节奏为「文件名（15px/600）→ 域名·大小·线程（12px/次要）→ 进度 → 操作」。

### 4.2 `motion.ts`

```ts
import type { Transition, Variants } from "framer-motion";

/** 统一弹簧。禁止线性/默认 ease 用于交互。 */
export const springs = {
  bouncy: { type: "spring", stiffness: 400, damping: 15, mass: 0.8 },
  snappy: { type: "spring", stiffness: 500, damping: 20 },
  gentle: { type: "spring", stiffness: 200, damping: 20 },
  wobbly: { type: "spring", stiffness: 300, damping: 10 },
  // 进度条专用：弹簧但不过冲，避免“倒退”观感
  progress: { type: "spring", stiffness: 140, damping: 30, mass: 0.9 },
} as const satisfies Record<string, Transition>;

export const cardVariants: Variants = {
  initial: { opacity: 0, y: 36, scale: 0.96 },
  animate: { opacity: 1, y: 0, scale: 1, transition: springs.bouncy },
  exit: { opacity: 0, scale: 0.93, transition: springs.snappy },
};

export const panelVariants: Variants = {
  closed: { opacity: 0, y: 24, scale: 0.98 },
  open: { opacity: 1, y: 0, scale: 1, transition: springs.gentle },
  exit: { opacity: 0, y: 18, scale: 0.985, transition: springs.snappy },
};

export const iconCrossfade: Variants = {
  initial: { opacity: 0, scale: 0.6, rotate: -12 },
  animate: { opacity: 1, scale: 1, rotate: 0, transition: springs.bouncy },
  exit: { opacity: 0, scale: 0.8, rotate: 8, transition: springs.snappy },
};

export const pressable = {
  whileHover: { scale: 1.02 },
  whileTap: { scale: 0.965 },
  transition: springs.snappy,
};

export const toastMotion = {
  enter: { type: "spring", stiffness: 380, damping: 18, mass: 0.85 },
  exit: { type: "spring", stiffness: 520, damping: 26 },
};

/** reduced-motion 时返回即时过渡，供非 MotionConfig 覆盖的循环使用。 */
export const instant: Transition = { duration: 0.001 };
```

> 列表滚动不做弹性：仅 `TaskList` 使用原生滚动；卡片 hover 只允许 1px 位移。`AnimatePresence` 使用 `mode="popLayout"`，让兄弟项通过 FLIP 位移，避免高度重排。

### 4.3 设计 token（`tokens.css`）

```css
:root {
  /* 品牌色：静水 */
  --ink-950: #081113;
  --ink-900: #0c1719;
  --ink-800: #122023;
  --ink-700: #1b2e32;
  --paper-50: #f7f9f7;
  --paper-100: #eff3f1;

  --accent:      #0e8e9e;   /* 浅色模式主色 */
  --accent-2:    #2fa98c;
  --success:     #2e9e6b;
  --danger:      #c9553f;
  --warn:        #b5893c;

  --bg:          var(--paper-50);
  --surface:     #ffffff;
  --surface-2:   var(--paper-100);
  --text:        #10201f;
  --text-dim:    #5c706e;
  --hairline:    rgba(16, 32, 31, 0.08);

  --r-card: 16px;
  --r-ctl: 10px;
  --r-pill: 999px;

  --shadow-card: 0 24px 48px -32px rgba(8, 24, 26, 0.35);
  --inset-top: inset 0 1px 0 rgba(255, 255, 255, 0.7);

  --glow-rgb: 14, 142, 158;
  --theme-glow-factor: 1;       /* 深色 ×0.72 */
  --font-ui: "Segoe UI Variable Text", "Segoe UI", system-ui, "Noto Sans SC",
             "Microsoft YaHei UI", sans-serif;
}

:root[data-theme="dark"] {
  --accent:   #46c2cf;
  --accent-2: #79dcc0;
  --success:  #6fd39b;
  --danger:   #e58371;
  --warn:     #d9b36a;

  --bg:        #0a1214;
  --surface:   #0f1a1d;
  --surface-2: #142326;
  --text:      #e6efec;
  --text-dim:  #93a8a5;
  --hairline:  rgba(163, 209, 209, 0.10);

  --shadow-card: 0 28px 56px -30px rgba(0, 0, 0, 0.7);
  --inset-top: inset 0 1px 0 rgba(255, 255, 255, 0.05);
  --glow-rgb: 70, 194, 207;
  --theme-glow-factor: 0.72;
}
```

**材质**：卡片 = `surface` + 顶部 1px 高光（`--inset-top`）+ 纵向 4% 白/黑渐变 + 细描边；不使用大面积 backdrop-blur。数字一律 `font-variant-numeric: tabular-nums`。

**签名元素 · 水位线**：标题栏下 1px 分隔线，叠加一条 2px 的 accent→accent-2 渐变填充；宽度 = 活跃任务总体完成度（`transform: scaleX`）。空闲 1.2s 后归零并淡出；按下暂停时立即停止流动，不做回弹。它同时承担“全局进度”的语义，不额外加装饰。

### 4.4 光效 token 表（`glow.css` + `motionGate`）

| Token | 值 / 公式 | 用途 |
|---|---|---|
| `--glow-blur` | 4 / 9 / 14 / 20 px（按速度四档） | 进度条光层模糊 |
| `--glow-alpha` | `(0.18 + 0.38·t) × themeFactor` | 光层透明度 |
| `--glow-spread` | `scale(0.98 + 0.06·t)` | 光层扩散（transform） |
| `--done-pulse` | `0 0 0 1px rgba(success,.5)` + 光层 opacity .55→0 | 完成，800ms，只跑一次 |
| `--error-breathe` | opacity .18→.32→.18，2s infinite | 失败呼吸；暂停/完成即停 |
| `--panel-halo` | 顶部径向 `transparent 60% → accent 12%`，opacity .35→0，600ms | 添加面板打开一次 |
| `--ambient` | 径向渐变，opacity 深 .06 / 浅 .10，scale 1→1.1，16s | 全局氛围，默认关闭 |
| `--band-flow` | 2px 渐变带，`translateX(-30%→130%)` 6s linear infinite，opacity .3–.5 | 下载中卡片底边 |

速度映射：`t = sqrt(clamp(speed / 10 MB/s, 0, 1))`。
- 暂停 / 等待 / 完成 → 进度条光层 `opacity: 0`（无过渡残留）。
- 深色模式所有辉光透明度 ×0.72（比浅色低约 28%）。
- `prefers-reduced-motion: reduce` 时：关闭 `--band-flow`、`--error-breathe`、`--ambient`、完成脉冲；光层仅静态显示当前速度对应的透明度（无动画）。

**性能红线**：光效层统一 `position:absolute; pointer-events:none; will-change: opacity, transform;`；不使用 `box-shadow` 补间、不碰 `width/top/left/margin`。

### 4.5 动效分配表

| 场景 | 预设 | 细节 |
|---|---|---|
| 任务卡新增 | bouncy | y 36→0，scale .96→1，opacity 0→1 |
| 任务卡删除/完成 | snappy | scale .93，opacity 0；列表 FLIP |
| 进度条 | progress | `scaleX` 弹簧；数值 `useSpring` 平滑 |
| 添加面板 | gentle | 展开；关闭 snappy；顶部光晕 600ms |
| 按钮 | snappy | hover 1.02 / press .965 |
| 筛选切换 | snappy | 胶囊指示器共享 layoutId |
| 状态图标 | bouncy | 交叉淡入 + 轻微旋转 |
| Toast | bouncy 入 / snappy 出 | goey-toast blob 变形、悬停暂停 |
| 空状态 | gentle | 仅入场一次，不循环 |
| 滚动 | 无 | 禁止 overscroll 弹性 |

### 4.6 完成 Toast 与系统通知（统一分发）

**唯一入口**：`notifyDownloadComplete(task)`（`src/lib/notify.ts`），由 `sdm://completed` 事件触发，任何路径都不得绕过它。

```ts
// 语义规格（实现见阶段 5）
export async function notifyDownloadComplete(task: TaskSnapshot) {
  if (task.status !== "completed") return;

  // 1) 应用内 toast：始终入队。窗口可见时用户 5s 内必定看到。
  pushCompletionToast(task); // goey-toast，右下，5s，hover 暂停，队列

  // 2) 原生通知：仅在窗口不可见时发送，避免重复打扰。
  if (!settings.nativeNotification) return;
  if (await isWindowVisible()) return;

  try {
    let granted = await isPermissionGranted();
    if (!granted) granted = (await requestPermission()) === "granted";
    if (!granted) throw new Error("permission_denied");
    await sendNotification({
      title: "下载完成",
      body: `${truncate(task.filename, 48)} · ${formatBytes(task.totalBytes)}`,
    });
  } catch (err) {
    // 静默降级：仅记录日志；toast 已经在队列中，恢复窗口即可看到。
    console.warn("[sdm] native notification unavailable", err);
  }
}
```

- **Toast 内容**：文件类型图标、文件名（中间截断，保留扩展名）、大小、`打开文件` / `打开文件夹` 两个 action；右下角；5s；悬停暂停计时；连续完成自动排队（goey-toast 内置）。
- 若 toast 出现时任务已被移除，action 置灰并提示“任务已移除”。
- 原生通知失败（未安装 / 权限拒绝 / 开发模式 / 插件异常）→ 不弹错误、不重试；toast 仍在。
- 发送原生通知时登记 `pendingSelectTaskId`；用户在 90s 内把窗口唤到前台 → 自动选中该任务（Windows toast 点击回调的限制见 §0.4）。
- 设置项“完成时发送系统通知”默认开启；关闭后只走 toast。

---

## 5. 创意外观与创意功能

### 5.1 外观语言：「静水 · Stillwater」

- **意象**：深海墨绿为底，青色水流为主，玉色为次；所有光都像水下的折光，而不是霓虹。
- **配色**：单一强调色系（teal→jade），域名只影响一个 8px 圆点的色相（限定 160°–200°），不出现彩虹标签。
- **材质**：卡片像一块被打磨的深色石头：顶面一道 1px 高光，底部大范围柔和投影；悬停时仅抬升 1px，不放大。
- **排版**：数字优先；文件名 15/600，元信息 12/400 次级；中英文都用系统字体，避免下载字体。
- **图标**：Lucide 1.5px 描边；状态图标为自绘「水流三线」——下载中三条线错峰流动，暂停时冻结，完成时合并为一条水平线（呼应“水面归于平静”）。
- **水位线**：贯穿主界面的 2px 水位线，既是品牌符号也是全局进度。
- **深浅差异**：深色模式辉光透明度乘 0.72；浅色模式辉光更“宽而淡”，卡片阴影更短。

### 5.2 创意功能（3 个）

**① Tide · 速度潮汐舱**（默认展开 132px，可折叠为 44px）

- 底部常驻，但**只有存在活跃下载时才绘制 sparkline**；静止时显示“静水”与上次会话总量，无任何动画。
- 聚合速度用 `useSpring` 平滑；sparkline 1 Hz 采样，60 点，仅更新 `d` 属性（不触发重排）。
- 折叠/展开用 gentle；折叠状态显示一个迷你速度胶囊。
- 内嵌快捷限速（不限 / 1 / 5 / 10 / 20 MB/s），修改即调用引擎，不打开设置。
- 交互惊喜：完成一个任务时，sparkline 末端落下一颗 2px 光点并淡出（300ms），不改变布局。

**② Flow Advisor · 智能分段建议**（添加面板内，非独立页面）

- URL 输入停顿 500ms 后调用 `cmd_probe_url`；结果显示：大小、是否支持 Range、建议线程数、内容类型。
- 规则（前端与 Rust 同源，UI 只展示）：
  - 不支持 Range → 1，并提示“将单线程下载”；
  - < 8 MB → 4；< 64 MB → 6；< 512 MB → 8；< 4 GB → 12；≥ 4 GB → 16；
  - 若当前全局活跃连接已 > 24，建议值减 4（最低 4）；
  - 用户可随时拖动覆盖；滑块上方出现“建议 12”小标记，点击一键吸附。
- 线程 > 16 时滑块轨道变为琥珀色渐变，下方出现一行“激进模式：易触发服务器限流”；不弹窗。

**③ Fingerprint · 文件指纹**

- 完成后若开启哈希（默认开，≤4 GB），卡片“完成”徽标旁出现 `9f3a…c21e` 等宽小字与指纹图标；点击展开详情：完整 SHA-256、文件类型、大小、完成时间，可复制。
- 校验中状态为 `Verifying`，进度条变为细密的“哈希扫描”微光（仅 opacity），不阻塞列表。
- Toast 中带一个可复制的指纹 chip；若跳过哈希则显示“未校验”而不报错。
- 价值：下载大文件后可立即核对校验值；同时让“完成”不只是一种颜色。

> 额外的托盘「从剪贴板下载」作为托盘菜单项实现（不计入三个创意功能），复用 `cmd_clipboard_url`，识别到 http(s) 直接打开添加面板并预填。

### 5.3 关于页文案

```
Shizuna Download Manager  v0.1.0

作者 / Author：Shizuna
许可证 / License：PolyForm Noncommercial 1.0.0
（源码可见 · 允许非商业使用 · 禁止商业使用；这不是 OSI 定义的开源协议）
本项目的设计与大部分代码在 AI 辅助下完成。
Most of the design and most of the code were produced with AI assistance
（DeepSeek v4.1 Flash 1017）。

致谢：Tauri · React · Framer Motion · goey-toast · Lucide · reqwest · axum
```

（完整许可与第三方声明在开源时放入 `LICENSE` 与 `THIRD_PARTY.md`。）

---

## 6. Edge 扩展（MV3 · 隐形桥梁）

### 6.1 manifest.json

```json
{
  "manifest_version": 3,
  "name": "Shizuna Bridge",
  "version": "0.1.0",
  "description": "Silently hands browser downloads to Shizuna Download Manager.",
  "minimum_chrome_version": "109",
  "permissions": ["downloads", "cookies", "storage"],
  "host_permissions": ["http://127.0.0.1/*"],
  "optional_host_permissions": ["*://*/*"],
  "background": { "service_worker": "background.js" },
  "options_page": "options.html",
  "action": { "default_title": "Shizuna Bridge — 点击打开设置" },
  "icons": {
    "16": "icons/16.png",
    "32": "icons/32.png",
    "48": "icons/48.png",
    "128": "icons/128.png"
  }
}
```

### 6.2 接管流程（background.js 行为规格）

```
chrome.downloads.onCreated(item)
  ├─ 忽略：非 http/https、byExtensionId == 自己、blob:/data:、已处理 id
  ├─ 未启用 / 未填 secret → 不接管（浏览器原生下载）
  ├─ 立即 chrome.downloads.cancel(id) → chrome.downloads.erase({id})
  ├─ 并行：读 Settings；GET /v1/ping (450ms 超时)
  │    ├─ 失败 → chrome.downloads.download({url, filename, conflictAction:"uniquify"})
  │    │           badge "!" 4s → 清空；console.warn；结束
  │    └─ 成功 → 继续
  ├─ filename = basename(item.filename)
  ├─ referer = item.referrer ?? ""
  ├─ cookie：若有站点权限 → cookies.getAll({url}) → "a=b; c=d"；否则 ""
  ├─ POST /v1/enqueue（1.5s 超时，X-SDM-Secret）
  │    ├─ 202 → 静默成功（badge 保持启用标记）
  │    └─ 其它/网络错误 → 恢复下载 + badge "!" 4s
  └─ 记录 id/uid 到 3s 去重集合
```

- **不**使用 `declarativeNetRequest`，**不**使用阻塞式 `webRequest`，不扩大拦截范围。
- 恢复下载使用 `chrome.downloads.download`，Cookies 由浏览器上下文自动携带，文件不会丢。
- badge：启用且已配置 → 静态 `●`（teal）；失败短暂 `!`（amber）；停用 → 空。
- Service Worker 休眠后：所有配置从 `chrome.storage.local` 读取；`onCreated` 在顶层注册，唤醒后可立即工作。

### 6.3 Options 页结构

```
┌ Shizuna Bridge ────────────────────────────────┐
│  状态：● 已连接 127.0.0.1:7845                  │
│                                                │
│  端口    [ 7845 ]                              │
│  Secret  [ •••••••••••• ] [显示] [粘贴]         │
│                                                │
│  [✓] 启用接管浏览器下载                          │
│  [ ] 携带 Cookie（需授权站点访问）  [授权]       │
│      仅在你信任的网站上使用；扩展不与外网通信     │
│                                                │
│  [ 测试连接 ]  正在检测… / ✓ 密钥有效            │
│                                                │
│  所有数据仅在 127.0.0.1 与本扩展之间传输。       │
└────────────────────────────────────────────────┘
```

- 自动保存（`storage.local`），无需保存按钮；端口非法（1–65535）时红框提示。
- “测试连接”：`GET /v1/ping` 带 `X-SDM-Secret`；200 = 密钥有效，401 = secret 错误，超时 = 桌面端未运行。
- 关闭“启用接管”立即清空 badge；重新启用时若未配置 secret，打开 Options 并聚焦 secret。
- Cookie 开关触发 `chrome.permissions.request({ origins: ["*://*/*"] })`；拒绝则回滚开关并显示一行说明。

---

## 7. 分阶段实现与验收

| 阶段 | 内容 | 完成定义 |
|---|---|---|
| 1 | Rust 引擎 + 单元/集成测试 | `cargo test` 全绿；本地服务器验证 Range/续传/降级/限速 |
| 2 | Tauri 壳、axum 桥、命令、单实例 | `cargo run` 可列出/新增/暂停任务；`ping`/`enqueue` 通过 curl 测试 |
| 3 | 前端骨架（列表、添加、设置、空状态） | 能完成一次真实下载并看到 4Hz 进度 |
| 4 | 动画 + 光效 + reduced-motion | 验收 §4.2/§4.4；DevTools Performance 无长任务（>50ms） |
| 5 | Toast + 原生通知 + 降级 | 最小化/前台两种路径；权限拒绝回退 toast |
| 6 | 托盘、单实例、深链、关闭驻留 | 托盘菜单、tooltip、图标动效、退出持久化 |
| 7 | Edge 扩展 + 端到端 | 登录下载带 Cookie；SDM 关闭 → 原生恢复；secret 错误静默降级 |
| 8 | 打包（NSIS + MSI）、图标、关于页 | `tauri build` 生成安装包；安装/卸载/上下文菜单正常 |
| 9 | 验收回归 | 对照 §7.1 清单逐项打勾 |

### 7.1 验收对照

- [ ] 添加 URL 下载；1–32 线程可调、立即 N 段并发（非渐进）
- [ ] 暂停 → 恢复不重下（字节数不倒退）
- [ ] 进度辉光随速度；暂停熄灯；完成绿脉冲一次；失败红呼吸
- [ ] Windows 上动画流畅（无持续布局抖动）
- [ ] 完成后 ≤5s toast（文件名截断、大小、打开文件/文件夹）
- [ ] 最小化时原生通知；原生不可用 → toast
- [ ] 托盘驻留、菜单、单实例、安装包
- [ ] Edge 接管、Cookie、降级恢复、secret/端口错误不崩
- [ ] reduced-motion 下循环光效与脉冲关闭
- [ ] 关于页含作者、推荐协议、AI 声明

---

## 8. 许可证：PolyForm Noncommercial 1.0.0（已采用）

按确认结果采用 **PolyForm Noncommercial 1.0.0**，`LICENSE` 已放入仓库根目录。

需要明确的含义：

- 它是 **source-available（源码可见）** 许可，**不是 OSI 定义的开源协议**；任何“商业用途”都不被允许（个人学习、研究、非营利使用可以）。
- 允许查看、修改、分发，但分发时必须附带许可证与 Required Notice；不得用于商业产品/服务。
- 如果以后想允许商用、或想被称为“开源项目”，请改为 MIT（最宽松）或 AGPL-3.0（防闭源分叉）。代码不依赖许可证，切换只需替换 `LICENSE` 与关于页文案。
- 关于页已写明：作者 Shizuna；AI 参与（DeepSeek v4.1 Flash 1017）。
- 第三方依赖各自保留其许可证（Tauri/React/reqwest/axum 等），发布时建议附 `THIRD_PARTY.md`。

---

## 附录 A · 依赖与版本（2026-12 已核实）

**Rust**

| crate | 版本 | 备注 |
|---|---|---|
| tauri | 2.13 | stable 线（3.0 仍是 alpha） |
| tauri-build | 2.x | |
| tauri-plugin-notification / dialog / opener / single-instance / autostart / deep-link / clipboard-manager | 2.8 / 2.9 / 2.7 / 2.5 / 2.7 / 2.6 / 2.5 | 与 Tauri 2.13 同代 |
| axum | 0.8.9 | |
| reqwest | 0.13 | features: `rustls`, `stream`, `http2`, `json`；请求头 `Accept-Encoding: identity` |
| tokio | 1.54 | `rt-multi-thread`, `fs`, `sync`, `time`, `macros` |
| tokio-util | 0.7 | `CancellationToken` |
| tower-http | 0.7 | `cors` |
| serde / serde_json | 1 / 1 | |
| uuid | 1.29 | v4 + simple（生成 32 字节 secret 的 hex） |
| sha2 | 0.11 | 完成后校验 |
| thiserror | 2.0 | |
| url / dirs / hex | 2 / 7 / 0.4 | |

**前端**

| package | 版本 | 备注 |
|---|---|---|
| react / react-dom | 19.3 | |
| vite | 8.4 | Node ≥ 20（本机 v22） |
| @vitejs/plugin-react | 6.3 | |
| typescript | 5.9.3 | 刻意不用 7.x，避免新工具链兼容风险 |
| framer-motion | 15.0 | |
| sonner | 2.0.8 | goey-toast 的底层依赖 |
| goey-toast | 0.6.0 | blob 变形 toast，需 `import 'goey-toast/styles.css'` |
| zustand | 5.1 | |
| lucide-react | 1.87 | 1.5px 描边 |
| @tauri-apps/api | 2.13 | |
| @tauri-apps/cli | 2.13 | |
| @tauri-apps/plugin-notification / dialog / opener / autostart | 2.8 / 2.9 / 2.7 / 2.7 | |

**构建命令**

```bash
npm install
npm run tauri dev
npm run tauri build -- --bundles nsis   # 首选 .exe；需要 .msi 时加 wix
```

图标：`design/logo-1024.png` 经 `npx tauri icon design/logo-1024.png` 生成全尺寸；托盘另做 `tray-idle.png` / `tray-active.png`（16/32）。

---

## 9. 已确认事项

1. 引擎：**自研分段引擎**（reqwest + tokio，接口隔离）。已实现并通过 15 项测试。
2. 许可证：**PolyForm Noncommercial 1.0.0**，`LICENSE` 已落盘；关于页已标注非 OSI 开源、禁止商用。
3. 链接接管：**右键菜单「用 Shizuna 下载」+ sdm:// 深链**，不劫持默认浏览器。
4. 实现节奏：**阶段 1–2 先行**（引擎 + Tauri 壳 + 桥接 + 最小 UI），后续阶段按 §7 推进。
