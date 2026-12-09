use crate::commands;
use crate::settings::Settings;
use parking_lot::RwLock;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use url::Url;

fn normalise_extension(ext: &str) -> String {
    ext.trim().trim_start_matches('.').to_ascii_lowercase()
}

fn extension_from(path: &str) -> Option<String> {
    let last = path.rsplit('/').next().unwrap_or(path);
    let (name, _) = last.split_once('?').unwrap_or((last, ""));
    name.rsplit_once('.')
        .map(|(_, ext)| normalise_extension(ext))
        .filter(|ext| !ext.is_empty())
}

fn query_has_download_hint(url: &Url) -> bool {
    let lower = url.as_str().to_ascii_lowercase();
    [
        "download",
        "filename=",
        "attachment",
        "response-content-disposition",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn first_http_token(text: &str) -> Option<&str> {
    text.split_whitespace().find_map(|token| {
        let trimmed = token.trim_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | '(' | ')' | '[' | ']' | '<' | '>' | ',' | ';' | '，' | '。' | '；'
            )
        });
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            Some(trimmed)
        } else {
            None
        }
    })
}

pub fn detect_download_url(
    text: &str,
    require_extension: bool,
    allowed: &[String],
) -> Option<(String, String, Option<String>)> {
    let token = first_http_token(text)?;
    let parsed = Url::parse(token).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1") {
        return None;
    }
    let path = parsed.path();
    let ext = extension_from(path);
    if let Some(ext) = &ext {
        if matches!(ext.as_str(), "m3u8" | "mpd") {
            return None;
        }
    }
    let has_hint =
        query_has_download_hint(&parsed) || path.to_ascii_lowercase().contains("/download");
    let allowed_match = ext
        .as_deref()
        .map(|ext| allowed.iter().any(|item| normalise_extension(item) == ext))
        .unwrap_or(false);
    let web_page = ext
        .as_deref()
        .map(|ext| matches!(ext, "html" | "htm" | "php" | "asp" | "aspx" | "jsp"))
        .unwrap_or(false);
    let accept = if require_extension {
        allowed_match || has_hint
    } else {
        (ext.is_some() && !web_page) || has_hint
    };
    if !accept || (web_page && !has_hint) {
        return None;
    }
    let filename = parsed
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|segment| !segment.is_empty())
        .map(|segment| segment.to_string());
    Some((parsed.to_string(), host, filename))
}

pub fn spawn(app: AppHandle, settings: Arc<RwLock<Settings>>) {
    tauri::async_runtime::spawn(async move {
        let generation = Arc::new(AtomicU64::new(0));
        let mut last: Option<(String, Instant)> = None;
        let mut primed = false;
        loop {
            tokio::time::sleep(Duration::from_millis(700)).await;
            let (enabled, require_ext, allowed) = {
                let settings = settings.read();
                (
                    settings.clipboard_watch,
                    settings.clipboard_require_ext,
                    settings.clipboard_extensions.clone(),
                )
            };
            if !enabled {
                continue;
            }
            let Ok(text) = app.clipboard().read_text() else {
                continue;
            };
            if text.len() > 8192 {
                continue;
            }
            if !primed {
                // Prime on the first loop pass, even when it is not a URL, so
                // the first link copied after startup is not swallowed.
                primed = true;
                if let Some((url, _, _)) = detect_download_url(&text, require_ext, &allowed) {
                    last = Some((url, Instant::now()));
                }
                continue;
            }
            let Some((url, host, filename)) = detect_download_url(&text, require_ext, &allowed)
            else {
                continue;
            };
            if let Some((previous, at)) = &last {
                if previous == &url && at.elapsed() < Duration::from_secs(8) {
                    continue;
                }
            }
            last = Some((url.clone(), Instant::now()));

            let _ = app.emit(
                "sdm://clipboard-candidate",
                json!({
                    "url": url,
                    "host": host,
                    "filename": filename,
                }),
            );
            if let Ok(window) = commands::ensure_prompt_window(&app) {
                commands::position_prompt(&app, &window);
                let _ = window.show();
            }

            let ticket = generation.fetch_add(1, Ordering::SeqCst) + 1;
            let generation_ref = generation.clone();
            let app_ref = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(9)).await;
                if generation_ref.load(Ordering::SeqCst) == ticket {
                    if let Some(window) = app_ref.get_webview_window("prompt") {
                        let _ = window.hide();
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_files_and_ignores_web_pages() {
        let exts = vec!["zip".to_string(), "exe".to_string()];
        assert!(detect_download_url("https://example.com/a.zip", true, &exts).is_some());
        assert!(detect_download_url("https://example.com/page", true, &exts).is_none());
        assert!(detect_download_url("https://example.com/download?id=3", true, &exts).is_some());
        assert!(detect_download_url("https://example.com/live.m3u8", false, &exts).is_none());
        assert!(detect_download_url("http://127.0.0.1:7845/v1/ping", false, &exts).is_none());
    }
}
