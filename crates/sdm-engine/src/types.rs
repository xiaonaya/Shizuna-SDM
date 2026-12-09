use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type TaskId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Queued,
    Probing,
    Downloading,
    Paused,
    Merging,
    Verifying,
    Completed,
    Failed,
    Cancelled,
}

impl TaskStatus {
    pub fn as_u8(self) -> u8 {
        match self {
            TaskStatus::Queued => 0,
            TaskStatus::Probing => 1,
            TaskStatus::Downloading => 2,
            TaskStatus::Paused => 3,
            TaskStatus::Merging => 4,
            TaskStatus::Verifying => 5,
            TaskStatus::Completed => 6,
            TaskStatus::Failed => 7,
            TaskStatus::Cancelled => 8,
        }
    }

    pub fn from_u8(v: u8) -> TaskStatus {
        match v {
            1 => TaskStatus::Probing,
            2 => TaskStatus::Downloading,
            3 => TaskStatus::Paused,
            4 => TaskStatus::Merging,
            5 => TaskStatus::Verifying,
            6 => TaskStatus::Completed,
            7 => TaskStatus::Failed,
            8 => TaskStatus::Cancelled,
            _ => TaskStatus::Queued,
        }
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            TaskStatus::Probing
                | TaskStatus::Downloading
                | TaskStatus::Merging
                | TaskStatus::Verifying
        )
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            TaskStatus::Completed | TaskStatus::Failed | TaskStatus::Cancelled
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskSource {
    Ui,
    BrowserBridge,
    Tray,
    DeepLink,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSpec {
    pub url: String,
    pub filename: Option<String>,
    pub save_dir: PathBuf,
    /// 1..=32
    pub threads: u8,
    pub cookie: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    pub expected_sha256: Option<String>,
    #[serde(default)]
    pub mirrors: Vec<String>,
    /// 镜像校验强度。
    ///
    /// - `true`（默认，历史行为）：大小一致 **且** ETag / Last-Modified 也一致才接受镜像；
    /// - `false`：只要求大小一致，容忍镜像侧重写 ETag / Last-Modified（CDN、反代很常见）。
    ///
    /// 缺失时按 `true` 处理，保证老的 `tasks.json` 恢复后行为不变。
    #[serde(default = "mirror_strict_default")]
    pub mirror_strict: bool,
    pub source: TaskSource,
}

fn mirror_strict_default() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceView {
    pub url: String,
    pub host: String,
    pub primary: bool,
    pub healthy: bool,
    pub bytes_fetched: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentView {
    /// Stable lane / connection number for the lifetime of the task.
    pub index: u32,
    pub start: u64,
    pub end: u64,
    /// Bytes written in the current range.
    pub received: u64,
    /// Cumulative bytes written by this lane across all of its ranges.
    pub total_received: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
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
    pub peak_speed_bps: u64,
    pub avg_speed_bps: u64,
    pub eta_secs: Option<u64>,
    pub threads: u8,
    pub active_workers: u8,
    pub parts: u32,
    pub status: TaskStatus,
    pub supports_range: Option<bool>,
    pub error: Option<String>,
    pub sha256: Option<String>,
    pub sha256_skipped: bool,
    pub segments: Vec<SegmentView>,
    pub sources: Vec<SourceView>,
    pub created_at_ms: i64,
    pub completed_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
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
    Completed(TaskSnapshot),
    Warning {
        id: TaskId,
        message: String,
    },
    Tick {
        aggregate_speed_bps: u64,
        peak_speed_bps: u64,
        avg_speed_bps: u64,
        active: u32,
        queued: u32,
        received_today: u64,
    },
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub max_concurrent: usize,
    pub default_threads: u8,
    pub global_limit_bps: Option<u64>,
    pub user_agent: String,
    pub hash_after_complete: bool,
    pub hash_size_limit: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 3,
            default_threads: 8,
            global_limit_bps: None,
            user_agent: format!("ShizunaDownloadManager/0.1 (+https://github.com/shizuna/sdm)"),
            hash_after_complete: true,
            hash_size_limit: 4 * 1024 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RestoredTask {
    pub id: TaskId,
    pub spec: DownloadSpec,
    pub status: TaskStatus,
    pub filename: String,
    pub save_path: PathBuf,
    pub total: Option<u64>,
    pub received: u64,
    pub sha256: Option<String>,
    pub error: Option<String>,
    pub created_at_ms: i64,
    pub completed_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedTask {
    pub id: TaskId,
    pub spec: DownloadSpec,
    pub filename: String,
    pub save_path: String,
    pub created_at_ms: i64,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("threads must be within 1..=32")]
    InvalidThreads,
    #[error("task not found")]
    NotFound,
    #[error("invalid url: {0}")]
    InvalidUrl(String),
    #[error("http error: {0}")]
    Http(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("engine runtime: {0}")]
    Runtime(String),
    #[error("cancelled")]
    Cancelled,
}

pub fn recommend_threads(total: Option<u64>, supports_range: bool) -> u8 {
    if !supports_range {
        return 1;
    }
    let Some(total) = total else {
        return 4;
    };
    const MB: u64 = 1024 * 1024;
    if total < 8 * MB {
        4
    } else if total < 64 * MB {
        6
    } else if total < 512 * MB {
        8
    } else if total < 4 * 1024 * MB {
        12
    } else {
        16
    }
}
