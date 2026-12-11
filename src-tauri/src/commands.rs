use crate::categories::CategoryStore;
use crate::scheduler;
use crate::settings::{new_secret, SpeedSchedule};
use crate::state::AppState;
use sdm_engine::{DownloadSpec, ProbeResult, TaskSnapshot, TaskSource, TaskStatus};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub default_threads: u8,
    pub max_concurrent: usize,
    pub global_limit_bps: u64,
    pub default_dir: String,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub notify_native: bool,
    pub ambient_glow: bool,
    pub progress_window: bool,
    pub windows_on_top: bool,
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
    pub bridge_port_actual: u16,
    pub bridge_running: bool,
    pub bridge_secret_masked: String,
    pub bridge_secret_set: bool,
    pub hash_after_complete: bool,
    pub hash_size_limit: u64,
    pub autostart_prompt_dismissed: bool,
    pub update_channel: String,
    pub last_seen_version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeInfo {
    pub port: u16,
    pub running: bool,
    pub secret_masked: String,
    pub secret_set: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutInfo {
    pub version: &'static str,
    pub author: &'static str,
    pub license: &'static str,
    pub ai_credit: &'static str,
    pub notice: &'static str,
}

fn view(state: &AppState) -> SettingsView {
    let settings = state.settings.read();
    SettingsView {
        default_threads: settings.default_threads,
        max_concurrent: settings.max_concurrent,
        global_limit_bps: settings.global_limit_bps,
        default_dir: settings.default_dir.clone(),
        autostart: settings.autostart,
        close_to_tray: settings.close_to_tray,
        notify_native: settings.notify_native,
        ambient_glow: settings.ambient_glow,
        progress_window: settings.progress_window,
        windows_on_top: settings.windows_on_top,
        radius_soft: settings.radius_soft,
        clipboard_watch: settings.clipboard_watch,
        clipboard_require_ext: settings.clipboard_require_ext,
        clipboard_extensions: settings.clipboard_extensions.clone(),
        auto_categorize: settings.auto_categorize,
        speed_schedule: settings.speed_schedule.clone(),
        sound_enabled: settings.sound_enabled,
        sound_complete: settings.sound_complete,
        sound_error: settings.sound_error,
        sound_volume: settings.sound_volume,
        theme: settings.theme.clone(),
        mirror_strict: settings.mirror_strict,
        bridge_port: settings.bridge_port,
        bridge_port_actual: state.bridge.port.load(std::sync::atomic::Ordering::SeqCst),
        bridge_running: state
            .bridge
            .running
            .load(std::sync::atomic::Ordering::SeqCst),
        bridge_secret_masked: if settings.bridge_secret.is_empty() {
            String::new()
        } else {
            "•".repeat(12)
        },
        bridge_secret_set: !settings.bridge_secret.is_empty(),
        hash_after_complete: settings.hash_after_complete,
        hash_size_limit: settings.hash_size_limit,
        autostart_prompt_dismissed: settings.autostart_prompt_dismissed,
        update_channel: settings.update_channel.clone(),
        last_seen_version: settings.last_seen_version.clone(),
    }
}

#[tauri::command]
pub fn cmd_list_tasks(state: State<'_, AppState>) -> Vec<TaskSnapshot> {
    state.engine.snapshots()
}

/// 任务卡徽标用的 `id → 分类名`。分类只存在 `TaskStore` 里，引擎快照没有这个字段。
#[tauri::command]
pub fn cmd_task_categories(
    state: State<'_, AppState>,
) -> std::collections::HashMap<String, String> {
    state.store.categories()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddTaskRequest {
    pub url: String,
    pub save_dir: Option<String>,
    pub threads: Option<u8>,
    pub filename: Option<String>,
    pub expected_sha256: Option<String>,
    #[serde(default)]
    pub mirrors: Option<Vec<String>>,
}

#[tauri::command]
pub async fn cmd_add_task(
    state: State<'_, AppState>,
    req: AddTaskRequest,
) -> Result<String, String> {
    let (default_dir, default_threads, mirror_strict) = {
        let settings = state.settings.read();
        (
            settings.default_dir.clone(),
            settings.default_threads,
            settings.mirror_strict,
        )
    };
    let save_dir = req
        .save_dir
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(default_dir);
    let threads = req.threads.unwrap_or(default_threads).clamp(1, 32);
    let spec = DownloadSpec {
        url: req.url,
        filename: req.filename,
        save_dir: PathBuf::from(save_dir),
        threads,
        cookie: None,
        referer: None,
        user_agent: None,
        expected_sha256: req
            .expected_sha256
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        mirrors: req
            .mirrors
            .unwrap_or_default()
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect(),
        mirror_strict,
        source: TaskSource::Ui,
    };
    let id = state
        .engine
        .try_add(spec.clone())
        .map_err(|err| err.to_string())?;
    state.store.insert(&id, &spec);
    if let Some(snapshot) = state.engine.snapshot(&id) {
        state.store.apply(&snapshot);
    }
    Ok(id)
}

#[tauri::command]
pub async fn cmd_probe_url(state: State<'_, AppState>, url: String) -> Result<ProbeResult, String> {
    state
        .engine
        .probe(&url)
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn cmd_pause_task(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.engine.pause(&id).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn cmd_resume_task(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.engine.resume(&id).map_err(|err| err.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelRequest {
    pub id: String,
    #[serde(default)]
    pub delete_parts: bool,
}

#[tauri::command]
pub fn cmd_cancel_task(state: State<'_, AppState>, req: CancelRequest) -> Result<(), String> {
    state
        .engine
        .cancel(&req.id, req.delete_parts)
        .map_err(|err| err.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadRequest {
    pub id: String,
    pub threads: u8,
}

#[tauri::command]
pub fn cmd_set_task_threads(state: State<'_, AppState>, req: ThreadRequest) -> Result<(), String> {
    state
        .engine
        .set_threads(&req.id, req.threads)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn cmd_pause_all(state: State<'_, AppState>) {
    state.engine.pause_all();
}

#[tauri::command]
pub fn cmd_resume_all(state: State<'_, AppState>) {
    state.engine.resume_all();
}

#[tauri::command]
pub fn cmd_open_file(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let snapshot = state
        .engine
        .snapshot(&id)
        .ok_or_else(|| "task not found".to_string())?;
    if snapshot.status != TaskStatus::Completed {
        return Err("task is not completed".to_string());
    }
    app.opener()
        .open_path(snapshot.save_path, None::<&str>)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn cmd_reveal_file(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let snapshot = state
        .engine
        .snapshot(&id)
        .ok_or_else(|| "task not found".to_string())?;
    app.opener()
        .reveal_item_in_dir(snapshot.save_path)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn cmd_get_settings(state: State<'_, AppState>) -> SettingsView {
    view(&state)
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsPatch {
    pub default_threads: Option<u8>,
    pub max_concurrent: Option<usize>,
    pub global_limit_bps: Option<u64>,
    pub default_dir: Option<String>,
    pub autostart: Option<bool>,
    pub close_to_tray: Option<bool>,
    pub notify_native: Option<bool>,
    pub ambient_glow: Option<bool>,
    pub progress_window: Option<bool>,
    pub windows_on_top: Option<bool>,
    pub radius_soft: Option<bool>,
    pub clipboard_watch: Option<bool>,
    pub clipboard_require_ext: Option<bool>,
    pub clipboard_extensions: Option<Vec<String>>,
    pub auto_categorize: Option<bool>,
    pub speed_schedule: Option<SpeedSchedule>,
    pub sound_enabled: Option<bool>,
    pub sound_complete: Option<bool>,
    pub sound_error: Option<bool>,
    pub sound_volume: Option<u8>,
    pub theme: Option<String>,
    pub mirror_strict: Option<bool>,
    pub bridge_port: Option<u16>,
    pub hash_after_complete: Option<bool>,
    pub hash_size_limit: Option<u64>,
    pub autostart_prompt_dismissed: Option<bool>,
    pub update_channel: Option<String>,
    pub last_seen_version: Option<String>,
}

#[tauri::command]
pub fn cmd_update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<SettingsView, String> {
    {
        let mut settings = state.settings.write();
        if let Some(value) = patch.default_threads {
            if !(1..=32).contains(&value) {
                return Err("线程数必须在 1–32".to_string());
            }
            settings.default_threads = value;
        }
        if let Some(value) = patch.max_concurrent {
            if !(1..=16).contains(&value) {
                return Err("并发任务数必须在 1–16".to_string());
            }
            settings.max_concurrent = value;
        }
        if let Some(value) = patch.global_limit_bps {
            settings.global_limit_bps = value;
        }
        if let Some(value) = patch.default_dir {
            if value.trim().is_empty() {
                return Err("默认目录不能为空".to_string());
            }
            std::fs::create_dir_all(&value).map_err(|err| err.to_string())?;
            settings.default_dir = value;
        }
        if let Some(value) = patch.autostart {
            settings.autostart = value;
        }
        if let Some(value) = patch.close_to_tray {
            settings.close_to_tray = value;
        }
        if let Some(value) = patch.notify_native {
            settings.notify_native = value;
        }
        if let Some(value) = patch.ambient_glow {
            settings.ambient_glow = value;
        }
        if let Some(value) = patch.progress_window {
            settings.progress_window = value;
            // 重新打开设置里的开关时，允许自动显示重新接管。
            if value {
                state.progress_hidden.store(false, Ordering::Relaxed);
            }
        }
        if let Some(value) = patch.windows_on_top {
            settings.windows_on_top = value;
        }
        if let Some(value) = patch.radius_soft {
            settings.radius_soft = value;
        }
        if let Some(value) = patch.clipboard_watch {
            settings.clipboard_watch = value;
        }
        if let Some(value) = patch.clipboard_require_ext {
            settings.clipboard_require_ext = value;
        }
        if let Some(value) = patch.clipboard_extensions {
            settings.clipboard_extensions = value
                .into_iter()
                .map(|item| item.trim().trim_start_matches('.').to_ascii_lowercase())
                .filter(|item| !item.is_empty())
                .collect();
        }
        if let Some(value) = patch.auto_categorize {
            settings.auto_categorize = value;
        }
        if let Some(value) = patch.speed_schedule {
            settings.speed_schedule = value;
        }
        if let Some(value) = patch.sound_enabled {
            settings.sound_enabled = value;
        }
        if let Some(value) = patch.sound_complete {
            settings.sound_complete = value;
        }
        if let Some(value) = patch.sound_error {
            settings.sound_error = value;
        }
        if let Some(value) = patch.sound_volume {
            settings.sound_volume = value.min(100);
        }
        if let Some(value) = patch.theme {
            settings.theme = value;
        }
        if let Some(value) = patch.mirror_strict {
            settings.mirror_strict = value;
        }
        if let Some(value) = patch.bridge_port {
            if value == 0 {
                return Err("端口必须大于 0".to_string());
            }
            settings.bridge_port = value;
        }
        if let Some(value) = patch.hash_after_complete {
            settings.hash_after_complete = value;
        }
        if let Some(value) = patch.hash_size_limit {
            settings.hash_size_limit = value;
        }
        if let Some(value) = patch.autostart_prompt_dismissed {
            settings.autostart_prompt_dismissed = value;
        }
        if let Some(value) = patch.update_channel {
            let channel = if value == "preview" { "preview" } else { "stable" };
            settings.update_channel = channel.to_string();
        }
        if let Some(value) = patch.last_seen_version {
            settings.last_seen_version = value;
        }
        settings
            .save(&state.config_dir)
            .map_err(|err| err.to_string())?;

        scheduler::apply_now(&settings, &state.engine);
        state.engine.set_max_concurrent(settings.max_concurrent);
    }

    // 置顶开关要立刻作用到已经开着的独立小窗
    if let Some(value) = patch.windows_on_top {
        for (label, window) in app.webview_windows() {
            if matches!(label.as_str(), "add" | "progress" | "achievement") {
                let _ = window.set_always_on_top(value);
            }
        }
    }
    Ok(view(&state))
}

#[tauri::command]
pub fn cmd_get_bridge_info(state: State<'_, AppState>) -> BridgeInfo {
    let settings = state.settings.read();
    BridgeInfo {
        port: state.bridge.port.load(std::sync::atomic::Ordering::SeqCst),
        running: state
            .bridge
            .running
            .load(std::sync::atomic::Ordering::SeqCst),
        secret_masked: if settings.bridge_secret.is_empty() {
            String::new()
        } else {
            "•".repeat(12)
        },
        secret_set: !settings.bridge_secret.is_empty(),
    }
}

#[tauri::command]
pub fn cmd_reveal_secret(state: State<'_, AppState>) -> String {
    state.settings.read().bridge_secret.clone()
}

#[tauri::command]
pub fn cmd_regenerate_secret(state: State<'_, AppState>) -> Result<String, String> {
    let secret = new_secret();
    {
        let mut settings = state.settings.write();
        settings.bridge_secret = secret.clone();
        settings
            .save(&state.config_dir)
            .map_err(|err| err.to_string())?;
    }
    Ok(secret)
}

#[tauri::command]
pub fn cmd_clipboard_url(app: AppHandle) -> Option<String> {
    let text = app.clipboard().read_text().ok()?;
    let text = text.trim();
    if text.starts_with("http://") || text.starts_with("https://") {
        Some(text.to_string())
    } else {
        None
    }
}

#[tauri::command]
pub fn cmd_get_about() -> AboutInfo {
    AboutInfo {
        version: env!("CARGO_PKG_VERSION"),
        author: "Shizuna",
        license: "AGPL-3.0-only",
        ai_credit: "DeepSeek-V4.1-Flash 1017 推理强度 Max",
        notice: "设计与大部分代码在 AI 辅助下完成。AGPL-3.0 是 OSI 认可的开源协议；修改版若作为网络服务提供，需向用户提供对应源码。",
    }
}

pub(crate) fn ensure_progress_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    let on_top = app.state::<AppState>().settings.read().windows_on_top;
    if let Some(window) = app.get_webview_window("progress") {
        return Ok(window);
    }
    let window =
        WebviewWindowBuilder::new(app, "progress", WebviewUrl::App("progress.html".into()))
            .title("Shizuna · 下载")
            .inner_size(410.0, 300.0)
            .min_inner_size(360.0, 160.0)
            .decorations(false)
            .transparent(false)
            .always_on_top(on_top)
            .skip_taskbar(true)
            .resizable(false)
            .shadow(false)
            .focused(false)
            .visible(false)
            .build()
            .map_err(|err| err.to_string())?;

    if let Ok(Some(monitor)) = window.current_monitor() {
        let scale = monitor.scale_factor();
        let size = monitor.size();
        let origin = monitor.position();
        let width = (410.0 * scale) as i32;
        let height = (380.0 * scale) as i32;
        let margin = (14.0 * scale) as i32;
        let _ = window.set_position(PhysicalPosition::new(
            origin.x + size.width as i32 - width - margin,
            origin.y + size.height as i32 - height - margin,
        ));
    }
    crate::round_window_corners(&window);
    Ok(window)
}

#[tauri::command]
pub fn cmd_show_progress_window(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    // 用户手动关掉后，自动轮询不能再把它拉回来；显式开关会清掉这个标记。
    if state.progress_hidden.load(Ordering::Relaxed) {
        return Ok(());
    }
    let window = ensure_progress_window(&app)?;
    let _ = window.show();
    Ok(())
}

#[tauri::command]
pub fn cmd_toggle_progress_window(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let window = ensure_progress_window(&app)?;
    let visible = window.is_visible().unwrap_or(false);
    if visible {
        state.progress_hidden.store(true, Ordering::Relaxed);
        let _ = window.hide();
        Ok(false)
    } else {
        state.progress_hidden.store(false, Ordering::Relaxed);
        let _ = window.show();
        let _ = window.set_focus();
        Ok(true)
    }
}

#[tauri::command]
pub fn cmd_hide_progress_window(app: AppHandle, state: State<'_, AppState>) {
    state.progress_hidden.store(true, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window("progress") {
        let _ = window.hide();
    }
}

/// 「新增下载」弹窗：无边框、贴主窗口居中、带默认尺寸
const ADD_W: f64 = 528.0;
const ADD_H: f64 = 564.0;

pub(crate) fn ensure_add_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    let on_top = app.state::<AppState>().settings.read().windows_on_top;
    if let Some(window) = app.get_webview_window("add") {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(app, "add", WebviewUrl::App("add.html".into()))
        .title("Shizuna · 新增下载")
        .inner_size(ADD_W, ADD_H)
        .decorations(false)
        .transparent(true)
        .always_on_top(on_top)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()
        .map_err(|err| err.to_string())?;
    crate::round_window_corners(&window);
    Ok(window)
}

/// 把弹窗摆到主窗口中间稍偏上的位置
fn center_add_window(app: &AppHandle, window: &tauri::WebviewWindow) {
    let Some(host) = app.get_webview_window("main") else {
        return;
    };
    let (Ok(outer), Ok(pos)) = (host.outer_size(), host.outer_position()) else {
        return;
    };
    let Ok(own) = window.outer_size() else {
        return;
    };
    let x = pos.x + (outer.width as i32 - own.width as i32) / 2;
    let y = pos.y + (outer.height as i32 - own.height as i32) / 2 - 24;
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

#[tauri::command]
pub fn cmd_open_add_window(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<(), String> {
    *state.add_url.lock() = Some(url);
    // add 窗口在 setup 里预创建；这里只负责摆位置和显示，避免临时建窗出现空白。
    let window = ensure_add_window(&app)?;
    center_add_window(&app, &window);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit("sdm://add-open", ());
    Ok(())
}

#[tauri::command]
pub fn cmd_take_add_url(state: State<'_, AppState>) -> Option<String> {
    state.add_url.lock().take()
}

#[tauri::command]
pub fn cmd_close_add_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("add") {
        let _ = window.hide();
    }
}

/// 屏幕右上角的「成就」提示小窗尺寸（逻辑像素，宽度固定、高度由页面自己收）。
const ACHIEVEMENT_W: f64 = 380.0;
const ACHIEVEMENT_H: f64 = 150.0;

/// 主窗口推给成就小窗的事件负载。字段与前端 `AchievementPayload` 一一对应。
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AchievementPayload {
    pub id: String,
    pub overline: String,
    pub title: String,
    #[serde(default)]
    pub meta: Option<String>,
    #[serde(default)]
    pub tone: Option<String>,
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub file_id: Option<String>,
}

pub(crate) fn ensure_achievement_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    let on_top = app.state::<AppState>().settings.read().windows_on_top;
    if let Some(window) = app.get_webview_window("achievement") {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(
        app,
        "achievement",
        WebviewUrl::App("achievement.html".into()),
    )
    .title("Shizuna · 完成")
    .inner_size(ACHIEVEMENT_W, ACHIEVEMENT_H)
    .decorations(false)
    .transparent(true)
    .always_on_top(on_top)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .focused(false)
    .visible(false)
    .build()
    .map_err(|err| err.to_string())?;
    position_achievement(app, &window);
    Ok(window)
}

/// 贴在屏幕右上角：优先跟随主窗口所在那块屏，退而求其次用主屏 / 小窗自己的屏。
pub(crate) fn position_achievement(app: &AppHandle, window: &tauri::WebviewWindow) {
    let monitor = app
        .get_webview_window("main")
        .and_then(|main| main.current_monitor().ok().flatten())
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let size = monitor.size();
        let origin = monitor.position();
        let width = (ACHIEVEMENT_W * scale) as i32;
        let margin_x = (14.0 * scale) as i32;
        let margin_y = (10.0 * scale) as i32;
        let _ = window.set_position(PhysicalPosition::new(
            origin.x + size.width as i32 - width - margin_x,
            origin.y + margin_y,
        ));
    }
}

#[tauri::command]
pub fn cmd_show_achievement(app: AppHandle, payload: AchievementPayload) -> Result<(), String> {
    let window = ensure_achievement_window(&app)?;
    position_achievement(&app, &window);
    let _ = window.show();
    let _ = app.emit_to("achievement", "sdm://achievement", payload);
    Ok(())
}

#[tauri::command]
pub fn cmd_hide_achievement(app: AppHandle) {
    if let Some(window) = app.get_webview_window("achievement") {
        let _ = window.hide();
    }
}

#[tauri::command]
pub fn cmd_show_main_window(app: AppHandle) {
    crate::show_main(&app);
}

#[tauri::command]
pub fn cmd_focus_task(app: AppHandle, id: String) -> Result<(), String> {
    crate::show_main(&app);
    let _ = app.emit("sdm://select-task", serde_json::json!({ "id": id }));
    Ok(())
}

pub(crate) fn ensure_prompt_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    if let Some(window) = app.get_webview_window("prompt") {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(app, "prompt", WebviewUrl::App("prompt.html".into()))
        .title("Shizuna · 检测到链接")
        .inner_size(430.0, 200.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .visible(false)
        .build()
        .map_err(|err| err.to_string())?;
    position_prompt(app, &window);
    Ok(window)
}

pub(crate) fn position_prompt(app: &AppHandle, window: &tauri::WebviewWindow) {
    if let Ok(Some(monitor)) = window.current_monitor() {
        let scale = monitor.scale_factor();
        let size = monitor.size();
        let origin = monitor.position();
        let progress_visible = app
            .get_webview_window("progress")
            .and_then(|win| win.is_visible().ok())
            .unwrap_or(false);
        let offset = if progress_visible {
            (220.0 * scale) as i32
        } else {
            0
        };
        let width = (430.0 * scale) as i32;
        let height = (200.0 * scale) as i32;
        let margin = (14.0 * scale) as i32;
        let _ = window.set_position(PhysicalPosition::new(
            origin.x + size.width as i32 - width - margin,
            origin.y + size.height as i32 - height - margin - offset,
        ));
    }
}

#[tauri::command]
pub fn cmd_hide_prompt_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("prompt") {
        let _ = window.hide();
    }
}

#[tauri::command]
pub fn cmd_enqueue_clipboard(
    state: State<'_, AppState>,
    url: String,
    filename: Option<String>,
) -> Result<String, String> {
    let (default_dir, default_threads, mirror_strict) = {
        let settings = state.settings.read();
        (
            settings.default_dir.clone(),
            settings.default_threads,
            settings.mirror_strict,
        )
    };
    let spec = DownloadSpec {
        url,
        filename: filename.filter(|value| !value.trim().is_empty()),
        save_dir: PathBuf::from(default_dir),
        threads: default_threads,
        cookie: None,
        referer: None,
        user_agent: None,
        expected_sha256: None,
        mirrors: Vec::new(),
        mirror_strict,
        source: TaskSource::BrowserBridge,
    };
    let id = state
        .engine
        .try_add(spec.clone())
        .map_err(|err| err.to_string())?;
    state.store.insert(&id, &spec);
    if let Some(snapshot) = state.engine.snapshot(&id) {
        state.store.apply(&snapshot);
    }
    Ok(id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryInfo {
    pub count: usize,
    pub ids: Vec<String>,
}

#[tauri::command]
pub fn cmd_get_recovery(state: State<'_, AppState>) -> RecoveryInfo {
    let ids = state.recovered.lock().clone();
    RecoveryInfo {
        count: ids.len(),
        ids,
    }
}

#[tauri::command]
pub fn cmd_resume_recovered(state: State<'_, AppState>) -> usize {
    let ids: Vec<String> = state.recovered.lock().drain(..).collect();
    let mut resumed = 0;
    for id in ids {
        if state.engine.resume(&id).is_ok() {
            resumed += 1;
        }
    }
    resumed
}

#[tauri::command]
pub fn cmd_get_categories(state: State<'_, AppState>) -> CategoryStore {
    state.categories.read().clone()
}

#[tauri::command]
pub fn cmd_update_categories(
    state: State<'_, AppState>,
    store: CategoryStore,
) -> Result<CategoryStore, String> {
    for rule in &store.rules {
        if rule.name.trim().is_empty() {
            return Err("分类名称不能为空".into());
        }
        if rule.target.trim().is_empty() {
            return Err(format!("分类「{}」缺少目标目录", rule.name));
        }
        if std::path::Path::new(&rule.target)
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            return Err(format!("分类「{}」的目标目录不合法", rule.name));
        }
    }
    let mut normalised = store.clone();
    for rule in &mut normalised.rules {
        rule.extensions = rule
            .extensions
            .iter()
            .map(|ext| ext.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|ext| !ext.is_empty())
            .collect();
    }
    normalised
        .save(&state.config_dir)
        .map_err(|err| err.to_string())?;
    *state.categories.write() = normalised.clone();
    Ok(normalised)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryPreview {
    pub name: String,
    pub color: String,
    pub target: String,
}

#[tauri::command]
pub fn cmd_test_category(state: State<'_, AppState>, filename: String) -> Option<CategoryPreview> {
    let base = PathBuf::from(&state.settings.read().default_dir);
    let categories = state.categories.read();
    let (rule, target) = categories.preview(&filename, &base)?;
    Some(CategoryPreview {
        name: rule.name,
        color: rule.color,
        target: target.to_string_lossy().to_string(),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeDirRequest {
    pub id: String,
    pub dir: String,
}

#[tauri::command]
pub fn cmd_change_task_dir(
    state: State<'_, AppState>,
    req: ChangeDirRequest,
) -> Result<String, String> {
    if req.dir.trim().is_empty() {
        return Err("保存目录不能为空".into());
    }
    let mut spec = state
        .store
        .spec_for(&req.id)
        .ok_or_else(|| "找不到该任务的原始链接".to_string())?;
    spec.save_dir = PathBuf::from(req.dir);
    spec.filename = None;
    state
        .engine
        .cancel(&req.id, true)
        .map_err(|err| err.to_string())?;
    state.store.remove(&req.id);
    let new_id = state
        .engine
        .try_add(spec.clone())
        .map_err(|err| err.to_string())?;
    state.store.insert(&new_id, &spec);
    if let Some(snapshot) = state.engine.snapshot(&new_id) {
        state.store.apply(&snapshot);
    }
    Ok(new_id)
}

#[tauri::command]
pub fn cmd_retry_archive(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let snapshot = state
        .engine
        .snapshot(&id)
        .ok_or_else(|| "task not found".to_string())?;
    let rule = state
        .categories
        .read()
        .classify(&snapshot.filename)
        .ok_or_else(|| "没有匹配的分类规则".to_string())?;
    let base = PathBuf::from(&state.settings.read().default_dir);
    let old = PathBuf::from(&snapshot.save_path);
    let new_path = crate::categories::archive_file(&rule, &old, &base)?;
    state
        .engine
        .relocate(&id, new_path.clone())
        .map_err(|err| err.to_string())?;
    state.store.set_category(&id, &rule.name);
    let _ = app.emit(
        "sdm://categorized",
        serde_json::json!({
            "id": id,
            "category": rule.name,
            "path": new_path.to_string_lossy(),
        }),
    );
    Ok(())
}


#[tauri::command]
pub fn cmd_take_launch_url(state: State<'_, AppState>) -> Option<String> {
    state.launch_url.lock().take()
}
