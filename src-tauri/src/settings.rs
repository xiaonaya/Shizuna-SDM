use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SpeedWindow {
    pub id: String,
    pub days: Vec<u8>,
    pub start: String,
    pub end: String,
    pub limit_bps: u64,
}

impl Default for SpeedWindow {
    fn default() -> Self {
        Self {
            id: "night".into(),
            days: vec![1, 2, 3, 4, 5, 6, 7],
            start: "02:00".into(),
            end: "08:00".into(),
            limit_bps: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SpeedSchedule {
    pub enabled: bool,
    pub fallback_limit_bps: u64,
    pub windows: Vec<SpeedWindow>,
}

impl Default for SpeedSchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            fallback_limit_bps: 2 * 1024 * 1024,
            windows: vec![SpeedWindow::default()],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub default_threads: u8,
    pub max_concurrent: usize,
    pub global_limit_bps: u64,
    pub default_dir: String,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub notify_native: bool,
    pub ambient_glow: bool,
    pub progress_window: bool,
    /// 独立窗口是否置顶（默认置顶）
    pub windows_on_top: bool,
    /// 减弱圆角（默认关 = Android 14–17 那种大圆角）
    pub radius_soft: bool,
    pub clipboard_watch: bool,
    pub clipboard_require_ext: bool,
    pub clipboard_extensions: Vec<String>,
    pub auto_categorize: bool,
    pub speed_schedule: SpeedSchedule,
    pub sound_enabled: bool,
    pub sound_complete: bool,
    pub sound_error: bool,
    pub sound_volume: u8,
    pub theme: String,
    pub mirror_strict: bool,
    pub bridge_port: u16,
    pub bridge_secret: String,
    pub hash_after_complete: bool,
    pub hash_size_limit: u64,
    /// 已经对“开启悬浮窗时建议开机启动”点过“不再提示”
    pub autostart_prompt_dismissed: bool,
    /// 更新渠道：stable（Release）/ preview（Preview）
    pub update_channel: String,
    /// 上次看过更新说明的版本号，用于“每版只弹一次”
    pub last_seen_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_threads: 8,
            max_concurrent: 3,
            global_limit_bps: 0,
            default_dir: default_download_dir(),
            autostart: false,
            close_to_tray: true,
            notify_native: true,
            ambient_glow: true,
            progress_window: false,
            windows_on_top: true,
            radius_soft: false,
            clipboard_watch: true,
            clipboard_require_ext: true,
            clipboard_extensions: "zip,rar,7z,tar,gz,exe,msi,msix,apk,dmg,iso,pdf,doc,docx,xls,xlsx,ppt,pptx,mp4,mkv,avi,mov,mp3,flac,wav,jpg,jpeg,png,webp".split(',').map(|s| s.to_string()).collect(),
            auto_categorize: true,
            speed_schedule: SpeedSchedule::default(),
            sound_enabled: true,
            sound_complete: true,
            sound_error: true,
            sound_volume: 70,
            theme: "stillwater-dark".into(),
            mirror_strict: true,
            bridge_port: 7845,
            bridge_secret: String::new(),
            hash_after_complete: true,
            hash_size_limit: 4 * 1024 * 1024 * 1024,
            autostart_prompt_dismissed: false,
            update_channel: "stable".into(),
            last_seen_version: String::new(),
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("settings.json");
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join("settings.json");
        let tmp = dir.join("settings.json.tmp");
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(&tmp, body)?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path)
    }
}

pub fn default_download_dir() -> String {
    let base = dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Shizuna").to_string_lossy().to_string()
}

pub fn new_secret() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}
