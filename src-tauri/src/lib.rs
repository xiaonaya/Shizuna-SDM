mod bridge;
mod categories;
mod clipboard;
mod commands;
mod dpapi;
mod errors;
mod scheduler;
mod settings;
mod state;
mod store;

use parking_lot::RwLock;
use sdm_engine::{Engine, EngineConfig, EngineEvent};
use serde_json::json;
use settings::{default_download_dir, new_secret, Settings};
use state::{AppState, BridgeStatus};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager};

pub(crate) fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn round_window_corners(window: &tauri::WebviewWindow) {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut core::ffi::c_void,
            attr: u32,
            value: *const core::ffi::c_void,
            size: u32,
        ) -> i32;
    }
    if let Ok(hwnd) = window.hwnd() {
        let preference: u32 = 2; // DWMWCP_ROUND
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd.0,
                33, // DWMWA_WINDOW_CORNER_PREFERENCE
                &preference as *const u32 as *const core::ffi::c_void,
                4,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn round_window_corners(_window: &tauri::WebviewWindow) {}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let new_download = MenuItem::with_id(app, "new", "新建下载", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause_all", "暂停全部", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, "resume_all", "开始全部", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[&show, &new_download, &sep1, &pause, &resume, &sep2, &quit],
    )?;

    let mut builder = TrayIconBuilder::with_id("tray")
        .menu(&menu)
        .tooltip("Shizuna Download Manager")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "new" => {
                show_main(app);
                let _ = app.emit("sdm://open-add", json!({}));
            }
            "pause_all" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.engine.pause_all();
                }
            }
            "resume_all" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.engine.resume_all();
                }
            }
            "quit" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.engine.shutdown();
                    let _ = state.store.save();
                }
                app.exit(0);
            }
            _ => {}
        });

    // 托盘用头部特写版：整张立绘缩到 16~32px 会糊成一团。
    if let Some(icon) = Image::from_bytes(include_bytes!("../icons/tray-idle.png"))
        .ok()
        .or_else(|| app.default_window_icon().cloned())
    {
        builder = builder.icon(icon);
    }

    let tray = builder.build(app)?;
    // Keep the handle alive for the whole app lifetime.
    std::mem::forget(tray);

    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let active_icon = Image::from_bytes(include_bytes!("../icons/tray-active.png")).ok();
        let idle_icon = Image::from_bytes(include_bytes!("../icons/tray-idle.png"))
            .ok()
            .or_else(|| handle.default_window_icon().cloned());
        let mut was_active = false;
        let mut tick = 0u32;
        loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;
            tick = tick.wrapping_add(1);
            let (active, speed) = if let Some(state) = handle.try_state::<AppState>() {
                let snapshots = state.engine.snapshots();
                let active = snapshots
                    .iter()
                    .filter(|task| task.status.is_active())
                    .count();
                let speed: u64 = snapshots
                    .iter()
                    .filter(|task| task.status == sdm_engine::TaskStatus::Downloading)
                    .map(|task| task.speed_bps)
                    .sum();
                (active, speed)
            } else {
                (0, 0)
            };
            if let Some(tray) = handle.tray_by_id("tray") {
                let tooltip = if active > 0 {
                    format!("Shizuna · {} 个下载中 · {}", active, format_speed(speed))
                } else {
                    "Shizuna · 静水".to_string()
                };
                let _ = tray.set_tooltip(Some(&tooltip));
                if active > 0 {
                    // Restrained two-second pulse: alternate a small coral dot.
                    if tick % 2 == 0 {
                        let icon = if tick % 4 == 0 {
                            active_icon.as_ref()
                        } else {
                            idle_icon.as_ref()
                        };
                        if let Some(icon) = icon {
                            let _ = tray.set_icon(Some(icon.clone()));
                        }
                    }
                } else if was_active {
                    if let Some(icon) = idle_icon.as_ref() {
                        let _ = tray.set_icon(Some(icon.clone()));
                    }
                }
            }
            was_active = active > 0;
        }
    });
    Ok(())
}

fn format_speed(bps: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    if bps == 0 {
        "0 B/s".to_string()
    } else if (bps as f64) >= MB {
        format!("{:.1} MB/s", bps as f64 / MB)
    } else {
        format!("{:.0} KB/s", bps as f64 / KB)
    }
}

fn spawn_forwarder(
    handle: tauri::AppHandle,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<EngineEvent>,
    engine: Engine,
    store: Arc<store::TaskStore>,
    categories: Arc<RwLock<categories::CategoryStore>>,
    settings: Arc<RwLock<Settings>>,
    seed_status: HashMap<String, sdm_engine::TaskStatus>,
) {
    tauri::async_runtime::spawn(async move {
        let mut last_status = seed_status;
        while let Some(event) = rx.recv().await {
            match event {
                EngineEvent::TaskUpserted(snapshot) => {
                    store.apply(&snapshot);
                    let previous = last_status.insert(snapshot.id.clone(), snapshot.status);
                    if snapshot.status == sdm_engine::TaskStatus::Failed
                        && previous != Some(sdm_engine::TaskStatus::Failed)
                    {
                        let info = errors::classify(
                            Some(snapshot.id.clone()),
                            snapshot.error.as_deref().unwrap_or(""),
                        );
                        let _ = handle.emit("sdm://error", &info);
                    }
                    let _ = handle.emit("sdm://task", &snapshot);
                }
                EngineEvent::TaskRemoved(id) => {
                    store.remove(&id);
                    let _ = handle.emit("sdm://task-removed", json!({ "id": id }));
                }
                EngineEvent::Completed(snapshot) => {
                    store.apply(&snapshot);
                    last_status.insert(snapshot.id.clone(), sdm_engine::TaskStatus::Completed);
                    let _ = handle.emit("sdm://task", &snapshot);
                    let _ = handle.emit("sdm://completed", &snapshot);

                    let auto = settings.read().auto_categorize;
                    if !auto {
                        continue;
                    }
                    let rule = categories.read().classify(&snapshot.filename);
                    let Some(rule) = rule else { continue };
                    let base = PathBuf::from(&settings.read().default_dir);
                    let old = PathBuf::from(&snapshot.save_path);
                    let rule_clone = rule.clone();
                    let app_handle = handle.clone();
                    let engine_ref = engine.clone();
                    let store_ref = store.clone();
                    let task_id = snapshot.id.clone();
                    tauri::async_runtime::spawn(async move {
                        let result = tokio::task::spawn_blocking(move || {
                            categories::archive_file(&rule_clone, &old, &base)
                        })
                        .await;
                        match result {
                            Ok(Ok(new_path)) => {
                                let _ = engine_ref.relocate(&task_id, new_path.clone());
                                store_ref.set_category(&task_id, &rule.name);
                                let _ = app_handle.emit(
                                    "sdm://categorized",
                                    json!({
                                        "id": task_id,
                                        "category": rule.name,
                                        "path": new_path.to_string_lossy(),
                                    }),
                                );
                            }
                            Ok(Err(err)) => {
                                let info = errors::make("CATEGORY_MOVE_FAILED", Some(task_id), err);
                                let _ = app_handle.emit("sdm://error", &info);
                            }
                            Err(err) => {
                                let info = errors::make(
                                    "CATEGORY_MOVE_FAILED",
                                    Some(task_id),
                                    err.to_string(),
                                );
                                let _ = app_handle.emit("sdm://error", &info);
                            }
                        }
                    });
                }
                EngineEvent::Warning { id, message } => {
                    let _ = handle.emit(
                        "sdm://notice",
                        json!({ "level": "warning", "taskId": id, "message": message }),
                    );
                }
                EngineEvent::Tick {
                    aggregate_speed_bps,
                    peak_speed_bps,
                    avg_speed_bps,
                    active,
                    queued,
                    received_today,
                } => {
                    let _ = handle.emit(
                        "sdm://tick",
                        json!({
                            "aggregateSpeedBps": aggregate_speed_bps,
                            "peakSpeedBps": peak_speed_bps,
                            "avgSpeedBps": avg_speed_bps,
                            "active": active,
                            "queued": queued,
                            "receivedToday": received_today,
                        }),
                    );
                }
            }
        }
    });
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            show_main(app);
            for arg in argv.iter().skip(1) {
                if arg.starts_with("http://")
                    || arg.starts_with("https://")
                    || arg.starts_with("sdm://")
                {
                    let _ = app.emit("sdm://open-url", json!({ "url": arg }));
                    break;
                }
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config_dir)?;

            let mut settings = Settings::load(&config_dir);
            if settings.bridge_secret.trim().is_empty() {
                settings.bridge_secret = new_secret();
            }
            if settings.default_dir.trim().is_empty() {
                settings.default_dir = default_download_dir();
            }
            let _ = std::fs::create_dir_all(&settings.default_dir);
            let _ = settings.save(&config_dir);

            let launch_url = std::env::args()
                .skip(1)
                .find(|arg| arg.starts_with("http://") || arg.starts_with("https://"));
            let settings = Arc::new(RwLock::new(settings));
            let categories = Arc::new(RwLock::new(categories::CategoryStore::load(&config_dir)));
            let _ = categories.read().save(&config_dir);
            let store = Arc::new(store::TaskStore::load(&config_dir));
            let (restored, recovered) = store.restore_plan();

            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            let cfg = {
                let s = settings.read();
                let limit = scheduler::effective_limit(
                    &s.speed_schedule,
                    s.global_limit_bps,
                    chrono::Local::now(),
                );
                EngineConfig {
                    max_concurrent: s.max_concurrent,
                    default_threads: s.default_threads,
                    global_limit_bps: if limit == 0 { None } else { Some(limit) },
                    user_agent: format!(
                        "ShizunaDownloadManager/{} (+https://github.com/shizuna/sdm)",
                        env!("CARGO_PKG_VERSION")
                    ),
                    hash_after_complete: s.hash_after_complete,
                    hash_size_limit: s.hash_size_limit,
                }
            };

            let engine = Engine::new(cfg, tx)?;
            let bridge_status = Arc::new(BridgeStatus::default());

            app.manage(AppState {
                engine: engine.clone(),
                settings: settings.clone(),
                bridge: bridge_status.clone(),
                config_dir: config_dir.clone(),
                store: store.clone(),
                categories: categories.clone(),
                recovered: parking_lot::Mutex::new(recovered),
                launch_url: parking_lot::Mutex::new(launch_url),
                add_url: parking_lot::Mutex::new(None),
                progress_hidden: std::sync::atomic::AtomicBool::new(false),
            });

            let seed_status: HashMap<String, sdm_engine::TaskStatus> = restored
                .iter()
                .map(|item| (item.id.clone(), item.status))
                .collect();
            spawn_forwarder(
                app.handle().clone(),
                rx,
                engine.clone(),
                store.clone(),
                categories.clone(),
                settings.clone(),
                seed_status,
            );

            if !restored.is_empty() {
                engine.restore(restored);
            }

            let saver = store.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(1000)).await;
                    let _ = saver.save_if_dirty();
                }
            });

            scheduler::spawn(settings.clone(), engine.clone());
            clipboard::spawn(app.handle().clone(), settings.clone());

            bridge::spawn(
                app.handle().clone(),
                engine,
                settings,
                bridge_status,
                config_dir,
                store,
            );

            if let Some(main) = app.get_webview_window("main") {
                if let Ok(Some(monitor)) = main.current_monitor() {
                    let scale = monitor.scale_factor();
                    let screen_w = monitor.size().width as f64 / scale;
                    let screen_h = monitor.size().height as f64 / scale;
                    let width = (screen_w * 0.92).clamp(980.0, 1180.0);
                    let height = (screen_h * 0.88).clamp(620.0, 760.0);
                    let _ = main.set_size(tauri::LogicalSize::new(width, height));
                    let _ = main.center();
                }
                round_window_corners(&main);
            }
            let _ = commands::ensure_progress_window(&app.handle().clone());
            let _ = commands::ensure_add_window(&app.handle().clone());
            let _ = commands::ensure_prompt_window(&app.handle().clone());
            let _ = commands::ensure_achievement_window(&app.handle().clone());

            build_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                // 这两个小窗只隐藏不销毁，避免下次重建时出现空白 / 不显示
                if matches!(window.label(), "add" | "progress") {
                    api.prevent_close();
                    if window.label() == "progress" {
                        if let Some(state) = app.try_state::<AppState>() {
                            state
                                .progress_hidden
                                .store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    let _ = window.hide();
                    return;
                }
                let close_to_tray = app
                    .try_state::<AppState>()
                    .map(|state| state.settings.read().close_to_tray)
                    .unwrap_or(false);
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::cmd_list_tasks,
            commands::cmd_task_categories,
            commands::cmd_add_task,
            commands::cmd_probe_url,
            commands::cmd_pause_task,
            commands::cmd_resume_task,
            commands::cmd_cancel_task,
            commands::cmd_set_task_threads,
            commands::cmd_pause_all,
            commands::cmd_resume_all,
            commands::cmd_open_file,
            commands::cmd_reveal_file,
            commands::cmd_get_settings,
            commands::cmd_update_settings,
            commands::cmd_get_bridge_info,
            commands::cmd_reveal_secret,
            commands::cmd_regenerate_secret,
            commands::cmd_clipboard_url,
            commands::cmd_get_about,
            commands::cmd_show_progress_window,
            commands::cmd_toggle_progress_window,
            commands::cmd_hide_progress_window,
            commands::cmd_show_achievement,
            commands::cmd_hide_achievement,
            commands::cmd_show_main_window,
            commands::cmd_focus_task,
            commands::cmd_get_recovery,
            commands::cmd_resume_recovered,
            commands::cmd_get_categories,
            commands::cmd_update_categories,
            commands::cmd_test_category,
            commands::cmd_hide_prompt_window,
            commands::cmd_enqueue_clipboard,
            commands::cmd_change_task_dir,
            commands::cmd_retry_archive,
            commands::cmd_take_launch_url,
            commands::cmd_open_add_window,
            commands::cmd_close_add_window,
            commands::cmd_take_add_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Shizuna");
}
