use super::auth::{host_ok, origin_allowed, secret_eq};
use super::BridgeCtx;
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use sdm_engine::{DownloadSpec, TaskSource};
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;

pub fn router(ctx: BridgeCtx) -> Router {
    Router::new()
        .route("/v1/ping", get(ping).options(preflight))
        .route("/v1/enqueue", post(enqueue).options(preflight))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(ctx)
}

fn error_response(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code }))).into_response()
}

fn with_cors(mut response: Response, headers: &HeaderMap, port: u16) -> Response {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        if origin_allowed(origin, port) {
            if let Ok(value) = HeaderValue::from_str(origin) {
                response
                    .headers_mut()
                    .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
            }
            response
                .headers_mut()
                .insert(header::VARY, HeaderValue::from_static("Origin"));
        }
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn header_secret(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-sdm-secret")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

fn host_from(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::HOST).and_then(|v| v.to_str().ok())
}

fn origin_from(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
}

async fn preflight(State(ctx): State<BridgeCtx>, headers: HeaderMap) -> Response {
    if !host_ok(host_from(&headers), ctx.port) {
        return error_response(StatusCode::FORBIDDEN, "bad_host");
    }
    let Some(origin) = origin_from(&headers) else {
        return StatusCode::NO_CONTENT.into_response();
    };
    if !origin_allowed(origin, ctx.port) {
        return error_response(StatusCode::FORBIDDEN, "bad_origin");
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    let out = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(origin) {
        out.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
    }
    out.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    out.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("content-type, x-sdm-secret"),
    );
    out.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static("600"),
    );
    // Chrome Private Network Access: allow the extension to call loopback.
    out.insert(
        axum::http::HeaderName::from_static("access-control-allow-private-network"),
        HeaderValue::from_static("true"),
    );
    out.insert(header::VARY, HeaderValue::from_static("Origin"));
    response
}

async fn ping(State(ctx): State<BridgeCtx>, headers: HeaderMap) -> Response {
    let port = ctx.port;
    if !host_ok(host_from(&headers), port) {
        return with_cors(
            error_response(StatusCode::FORBIDDEN, "bad_host"),
            &headers,
            port,
        );
    }
    if let Some(origin) = origin_from(&headers) {
        if !origin_allowed(origin, port) {
            return with_cors(
                error_response(StatusCode::FORBIDDEN, "bad_origin"),
                &headers,
                port,
            );
        }
    }
    if let Some(provided) = header_secret(&headers) {
        let expected = ctx.settings.read().bridge_secret.clone();
        if !secret_eq(&expected, &provided) {
            return with_cors(
                error_response(StatusCode::UNAUTHORIZED, "bad_secret"),
                &headers,
                port,
            );
        }
    }

    let theme = ctx.settings.read().theme.clone();
    let body = Json(json!({
        "pong": true,
        "app": "shizuna-download-manager",
        "version": env!("CARGO_PKG_VERSION"),
        "theme": theme,
    }))
    .into_response();
    with_cors(body, &headers, port)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnqueueReq {
    url: String,
    filename: Option<String>,
    referer: Option<String>,
    cookie: Option<String>,
    user_agent: Option<String>,
    secret: Option<String>,
    save_dir: Option<String>,
    threads: Option<u8>,
    expected_sha256: Option<String>,
    #[serde(default)]
    mirrors: Option<Vec<String>>,
}

async fn enqueue(
    State(ctx): State<BridgeCtx>,
    headers: HeaderMap,
    body: Result<Json<EnqueueReq>, JsonRejection>,
) -> Response {
    let port = ctx.port;

    if !host_ok(host_from(&headers), port) {
        return with_cors(
            error_response(StatusCode::FORBIDDEN, "bad_host"),
            &headers,
            port,
        );
    }
    if let Some(origin) = origin_from(&headers) {
        if !origin_allowed(origin, port) {
            return with_cors(
                error_response(StatusCode::FORBIDDEN, "bad_origin"),
                &headers,
                port,
            );
        }
    }

    let Json(req) = match body {
        Ok(body) => body,
        Err(_) => {
            return with_cors(
                error_response(StatusCode::BAD_REQUEST, "invalid_json"),
                &headers,
                port,
            )
        }
    };

    let expected = ctx.settings.read().bridge_secret.clone();
    let provided = header_secret(&headers)
        .or(req.secret.clone())
        .unwrap_or_default();
    if !secret_eq(&expected, &provided) {
        return with_cors(
            error_response(StatusCode::UNAUTHORIZED, "bad_secret"),
            &headers,
            port,
        );
    }

    let parsed = match url::Url::parse(&req.url) {
        Ok(parsed) if matches!(parsed.scheme(), "http" | "https") => parsed,
        _ => {
            return with_cors(
                error_response(StatusCode::BAD_REQUEST, "invalid_url"),
                &headers,
                port,
            )
        }
    };

    let (default_dir, default_threads, mirror_strict) = {
        let settings = ctx.settings.read();
        (
            settings.default_dir.clone(),
            settings.default_threads,
            settings.mirror_strict,
        )
    };
    let save_dir = PathBuf::from(
        req.save_dir
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(default_dir),
    );
    let threads = req.threads.unwrap_or(default_threads).clamp(1, 32);
    if let Err(err) = std::fs::create_dir_all(&save_dir) {
        eprintln!("[sdm] cannot create save dir: {err}");
        return with_cors(
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "save_dir"),
            &headers,
            port,
        );
    }

    let spec = DownloadSpec {
        url: parsed.to_string(),
        filename: req
            .filename
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        save_dir,
        threads,
        cookie: req.cookie.filter(|v| !v.is_empty()),
        referer: req.referer.filter(|v| !v.is_empty()),
        user_agent: req.user_agent.filter(|v| !v.is_empty()),
        expected_sha256: req
            .expected_sha256
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        mirrors: req
            .mirrors
            .unwrap_or_default()
            .into_iter()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .collect(),
        mirror_strict,
        source: TaskSource::BrowserBridge,
    };
    let id = ctx.engine.add(spec.clone());
    ctx.store.insert(&id, &spec);
    if let Some(snapshot) = ctx.engine.snapshot(&id) {
        ctx.store.apply(&snapshot);
    }

    with_cors(
        (StatusCode::ACCEPTED, Json(json!({ "id": id }))).into_response(),
        &headers,
        port,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use axum::body::Body;
    use axum::http::Request;
    use parking_lot::RwLock;
    use sdm_engine::{Engine, EngineConfig};
    use std::sync::Arc;
    use tower::ServiceExt;

    fn test_ctx() -> (BridgeCtx, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            bridge_secret: "a".repeat(64),
            default_dir: dir.path().to_string_lossy().to_string(),
            ..Default::default()
        };
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let engine = Engine::new(EngineConfig::default(), tx).unwrap();
        (
            BridgeCtx {
                engine,
                settings: Arc::new(RwLock::new(settings)),
                port: 7845,
                store: Arc::new(crate::store::TaskStore::load(dir.path())),
            },
            dir,
        )
    }

    fn request(method: &str, uri: &str) -> axum::http::request::Builder {
        Request::builder().method(method).uri(uri)
    }

    #[tokio::test]
    async fn ping_without_or_with_correct_secret() {
        let (ctx, _dir) = test_ctx();
        let res = router(ctx.clone())
            .oneshot(
                request("GET", "/v1/ping")
                    .header("host", "127.0.0.1:7845")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let res = router(ctx.clone())
            .oneshot(
                request("GET", "/v1/ping")
                    .header("host", "127.0.0.1:7845")
                    .header("x-sdm-secret", "a".repeat(64))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let res = router(ctx)
            .oneshot(
                request("GET", "/v1/ping")
                    .header("host", "127.0.0.1:7845")
                    .header("x-sdm-secret", "b".repeat(64))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn rejects_bad_host_and_origin() {
        let (ctx, _dir) = test_ctx();
        let res = router(ctx.clone())
            .oneshot(
                request("GET", "/v1/ping")
                    .header("host", "evil.example:7845")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        let res = router(ctx)
            .oneshot(
                request("GET", "/v1/ping")
                    .header("host", "127.0.0.1:7845")
                    .header("origin", "http://evil.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn preflight_echoes_extension_origin() {
        let (ctx, _dir) = test_ctx();
        let res = router(ctx)
            .oneshot(
                request("OPTIONS", "/v1/enqueue")
                    .header("host", "127.0.0.1:7845")
                    .header("origin", "chrome-extension://abcdef")
                    .header("access-control-request-method", "POST")
                    .header(
                        "access-control-request-headers",
                        "content-type, x-sdm-secret",
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            res.headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .unwrap(),
            "chrome-extension://abcdef"
        );
    }

    #[tokio::test]
    async fn enqueue_requires_secret_and_valid_url() {
        let (ctx, _dir) = test_ctx();
        let good_secret = "a".repeat(64);
        let payload = json!({
            "url": "http://127.0.0.1:9/file.bin",
            "filename": "file.bin",
            "referer": "http://example.com/",
            "cookie": "session=abc",
            "userAgent": "test-agent",
        })
        .to_string();

        let res = router(ctx.clone())
            .oneshot(
                request("POST", "/v1/enqueue")
                    .header("host", "127.0.0.1:7845")
                    .header("content-type", "application/json")
                    .header("x-sdm-secret", "b".repeat(64))
                    .body(Body::from(payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

        let invalid = json!({ "url": "file:///etc/passwd", "secret": good_secret }).to_string();
        let res = router(ctx.clone())
            .oneshot(
                request("POST", "/v1/enqueue")
                    .header("host", "127.0.0.1:7845")
                    .header("content-type", "application/json")
                    .body(Body::from(invalid))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);

        let res = router(ctx)
            .oneshot(
                request("POST", "/v1/enqueue")
                    .header("host", "127.0.0.1:7845")
                    .header("content-type", "application/json")
                    .header("origin", "chrome-extension://abcdef")
                    .header("x-sdm-secret", good_secret)
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::ACCEPTED);
        let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(value.get("id").and_then(|v| v.as_str()).is_some());
    }
}
