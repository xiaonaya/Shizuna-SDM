pub mod auth;
pub mod routes;

use crate::settings::Settings;
use crate::state::BridgeStatus;
use crate::store::TaskStore;
use parking_lot::RwLock;
use sdm_engine::Engine;
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

#[derive(Clone)]
pub struct BridgeCtx {
    pub engine: Engine,
    pub settings: Arc<RwLock<Settings>>,
    pub port: u16,
    pub store: Arc<TaskStore>,
}

/// Bind strictly to 127.0.0.1. If the configured port is busy, walk up to ten
/// ports and persist the one that worked so the extension stays in sync.
pub fn spawn(
    app: AppHandle,
    engine: Engine,
    settings: Arc<RwLock<Settings>>,
    status: Arc<BridgeStatus>,
    config_dir: PathBuf,
    store: Arc<TaskStore>,
) {
    tauri::async_runtime::spawn(async move {
        let configured = settings.read().bridge_port.max(1);
        let mut bound = None;
        for offset in 0..10u16 {
            let port = configured.saturating_add(offset);
            if port == 0 {
                continue;
            }
            match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
                Ok(listener) => {
                    bound = Some((port, listener));
                    break;
                }
                Err(_) => continue,
            }
        }

        let Some((port, listener)) = bound else {
            let _ = app.emit(
                "sdm://notice",
                json!({
                    "level": "error",
                    "message": format!("本地桥接启动失败：端口 {configured} 及后续端口均被占用"),
                }),
            );
            return;
        };

        if port != configured {
            {
                let mut settings = settings.write();
                settings.bridge_port = port;
                let _ = settings.save(&config_dir);
            }
            let _ = app.emit(
                "sdm://notice",
                json!({
                    "level": "warning",
                    "message": format!("端口 {configured} 被占用，桥接已改用 {port}"),
                }),
            );
        }

        status.port.store(port, Ordering::SeqCst);
        status.running.store(true, Ordering::SeqCst);
        let router = routes::router(BridgeCtx {
            engine,
            settings,
            port,
            store,
        });
        let _ = axum::serve(listener, router).await;
        status.running.store(false, Ordering::SeqCst);
    });
}
