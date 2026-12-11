use crate::categories::CategoryStore;
use crate::settings::Settings;
use crate::store::TaskStore;
use parking_lot::{Mutex, RwLock};
use sdm_engine::Engine;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16};
use std::sync::Arc;

pub struct BridgeStatus {
    pub port: AtomicU16,
    pub running: AtomicBool,
}

impl Default for BridgeStatus {
    fn default() -> Self {
        Self {
            port: AtomicU16::new(0),
            running: AtomicBool::new(false),
        }
    }
}

pub struct AppState {
    pub engine: Engine,
    pub settings: Arc<RwLock<Settings>>,
    pub bridge: Arc<BridgeStatus>,
    pub config_dir: PathBuf,
    pub store: Arc<TaskStore>,
    pub categories: Arc<RwLock<CategoryStore>>,
    pub recovered: Mutex<Vec<String>>,
    pub launch_url: Mutex<Option<String>>,
    /// 「新增下载」弹窗打开时要预填的链接
    pub add_url: Mutex<Option<String>>,
    /// 用户手动关掉悬浮进度窗后，自动显示不再把它拉回来
    pub progress_hidden: AtomicBool,
}
