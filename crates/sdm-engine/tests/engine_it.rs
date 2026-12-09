use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use parking_lot::Mutex;
use sdm_engine::{
    DownloadSpec, Engine, EngineConfig, EngineEvent, TaskSnapshot, TaskSource, TaskStatus,
};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

#[derive(Clone)]
struct SrvState {
    data: Arc<Vec<u8>>,
    no_range: bool,
    delay: Duration,
    etag: String,
    active: Arc<AtomicUsize>,
    max_active: Arc<AtomicUsize>,
    ranges: Arc<Mutex<Vec<Option<(u64, u64)>>>>,
    /// 0 = 一次性把整个 body 甩出去；>0 = 每 64 KiB 睡这么多毫秒地慢慢流，
    /// 这样缩线程时连接还开着，才能真正验证"读边界退出"。
    stream_ms: u64,
    /// 慢速流里被客户端中途掐断的 body 数（只在 `track_aborts` 打开后计数）。
    aborted: Arc<AtomicUsize>,
    track_aborts: Arc<std::sync::atomic::AtomicBool>,
}

struct Server {
    port: u16,
    state: SrvState,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

async fn spawn_server(size: usize, no_range: bool, delay_ms: u64) -> Server {
    spawn_server_etag(size, no_range, delay_ms, "test-etag").await
}

async fn spawn_server_etag(size: usize, no_range: bool, delay_ms: u64, etag: &str) -> Server {
    spawn_server_full(size, no_range, delay_ms, etag, 0).await
}

/// 慢速流式服务器：每 64 KiB 睡 `stream_ms` 毫秒，用来在连接飞行中途缩线程。
async fn spawn_slow_server(size: usize, stream_ms: u64) -> Server {
    spawn_server_full(size, false, 0, "slow-etag", stream_ms).await
}

async fn spawn_server_full(
    size: usize,
    no_range: bool,
    delay_ms: u64,
    etag: &str,
    stream_ms: u64,
) -> Server {
    let data: Vec<u8> = (0..size)
        .map(|i| (i.wrapping_mul(31).wrapping_add(7)) as u8)
        .collect();
    let state = SrvState {
        data: Arc::new(data),
        no_range,
        delay: Duration::from_millis(delay_ms),
        etag: etag.to_string(),
        active: Arc::new(AtomicUsize::new(0)),
        max_active: Arc::new(AtomicUsize::new(0)),
        ranges: Arc::new(Mutex::new(Vec::new())),
        stream_ms,
        aborted: Arc::new(AtomicUsize::new(0)),
        track_aborts: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let app = Router::new()
        .route("/file", get(file_handler))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Server {
        port,
        state,
        handle,
    }
}

async fn file_handler(State(state): State<SrvState>, headers: HeaderMap) -> Response {
    let now = state.active.fetch_add(1, Ordering::SeqCst) + 1;
    state.max_active.fetch_max(now, Ordering::SeqCst);
    let _guard = ActiveGuard(state.active.clone());

    if !state.delay.is_zero() {
        tokio::time::sleep(state.delay).await;
    }

    let data = &state.data;
    let len = data.len() as u64;
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| parse_range(v, len));
    state.ranges.lock().push(range);

    if state.no_range {
        return with_etag(full_response(data, false), &state.etag);
    }

    match range {
        Some((start, end)) if start < len => {
            let end = end.min(len - 1);
            let slice = data[start as usize..=end as usize].to_vec();
            let slice_len = slice.len();
            let body = if state.stream_ms == 0 {
                Body::from(slice)
            } else {
                slow_body(slice, state.stream_ms, &state)
            };
            with_etag(
                Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::ACCEPT_RANGES, "bytes")
                    .header(header::CONTENT_LENGTH, slice_len)
                    .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
                    .header(
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"test.bin\"",
                    )
                    .header(header::CONTENT_TYPE, "application/octet-stream")
                    .body(body)
                    .unwrap()
                    .into_response(),
                &state.etag,
            )
        }
        Some(_) => with_etag(
            Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                .body(Body::empty())
                .unwrap()
                .into_response(),
            &state.etag,
        ),
        None => with_etag(full_response(data, true), &state.etag),
    }
}

/// 慢速 body 被中止时才知道连接被掐断了，只有 Drop 能得到这个信号。
struct AbortGuard {
    completed: std::sync::atomic::AtomicBool,
    counter: Arc<AtomicUsize>,
    tracking: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for AbortGuard {
    fn drop(&mut self) {
        if !self.completed.load(Ordering::SeqCst)
            && self.tracking.load(Ordering::SeqCst)
        {
            self.counter.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// 64 KiB 一帧、帧间睡 `chunk_ms` 毫秒的慢速 body。
/// 用它才能让连接在缩线程时还开着，真正走到 worker 的读边界 retire 分支。
fn slow_body(slice: Vec<u8>, chunk_ms: u64, state: &SrvState) -> Body {
    const CHUNK: usize = 64 * 1024;
    let buf = Arc::new(slice);
    let guard = Arc::new(AbortGuard {
        completed: std::sync::atomic::AtomicBool::new(false),
        counter: state.aborted.clone(),
        tracking: state.track_aborts.clone(),
    });
    Body::from_stream(futures_util::stream::unfold(
        (buf, 0usize, guard),
        move |(buf, pos, guard)| async move {
            if pos >= buf.len() {
                guard.completed.store(true, Ordering::SeqCst);
                return None;
            }
            tokio::time::sleep(Duration::from_millis(chunk_ms)).await;
            let end = (pos + CHUNK).min(buf.len());
            let chunk = buf[pos..end].to_vec();
            // 最后一帧吐出就算正常完成：带 Content-Length 时 hyper 可能不再 poll 到 None。
            if end >= buf.len() {
                guard.completed.store(true, Ordering::SeqCst);
            }
            Some((Ok::<Vec<u8>, std::io::Error>(chunk), (buf, end, guard)))
        },
    ))
}

fn full_response(data: &[u8], accept_ranges: bool) -> Response {
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_LENGTH, data.len())
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"test.bin\"",
        )
        .header(header::CONTENT_TYPE, "application/octet-stream");
    if accept_ranges {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
    }
    builder
        .body(Body::from(data.to_vec()))
        .unwrap()
        .into_response()
}

fn with_etag(mut response: Response, etag: &str) -> Response {
    if let Ok(value) = axum::http::HeaderValue::from_str(etag) {
        response.headers_mut().insert(header::ETAG, value);
    }
    response
}

struct ActiveGuard(Arc<AtomicUsize>);
impl Drop for ActiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn parse_range(value: &str, len: u64) -> Option<(u64, u64)> {
    let value = value.strip_prefix("bytes=")?;
    let (a, b) = value.split_once('-')?;
    let start: u64 = a.parse().ok()?;
    let end = if b.is_empty() {
        len.saturating_sub(1)
    } else {
        b.parse::<u64>().ok()?.min(len.saturating_sub(1))
    };
    Some((start, end))
}

fn make_engine() -> (Engine, mpsc::UnboundedReceiver<EngineEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let cfg = EngineConfig {
        max_concurrent: 2,
        default_threads: 4,
        global_limit_bps: None,
        user_agent: "sdm-test/0.1".into(),
        hash_after_complete: true,
        hash_size_limit: 64 * 1024 * 1024,
    };
    (Engine::new(cfg, tx).unwrap(), rx)
}

fn spec(url: String, dir: &std::path::Path, threads: u8, hash: Option<String>) -> DownloadSpec {
    DownloadSpec {
        url,
        filename: Some("test.bin".into()),
        save_dir: dir.to_path_buf(),
        threads,
        cookie: None,
        referer: None,
        user_agent: None,
        expected_sha256: hash,
        mirrors: Vec::new(),
        mirror_strict: true,
        source: TaskSource::Ui,
    }
}

async fn wait_completed(
    rx: &mut mpsc::UnboundedReceiver<EngineEvent>,
    engine: &Engine,
    id: &str,
) -> TaskSnapshot {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let event = tokio::time::timeout(remaining, rx.recv())
            .await
            .expect("timed out waiting for completion");
        match event {
            Some(EngineEvent::Completed(snap)) if snap.id == id => return snap,
            Some(EngineEvent::TaskUpserted(snap)) if snap.id == id => {
                if snap.status == TaskStatus::Failed {
                    panic!("task failed: {:?}", snap.error);
                }
            }
            Some(_) => {}
            None => panic!("engine event channel closed"),
        }
        if let Some(snap) = engine.snapshot(id) {
            if snap.status == TaskStatus::Completed {
                return snap;
            }
            if snap.status == TaskStatus::Failed {
                panic!("task failed: {:?}", snap.error);
            }
        }
    }
}

fn hash_of(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn range_download_completes_and_merges() {
    let server = spawn_server(3 * 1024 * 1024, false, 0).await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();
    let expected = hash_of(&server.state.data);

    let url = format!("http://127.0.0.1:{}/file", server.port);
    let id = engine.add(spec(url, dir.path(), 4, Some(expected)));
    let snap = wait_completed(&mut rx, &engine, &id).await;

    assert_eq!(snap.status, TaskStatus::Completed);
    assert_eq!(snap.supports_range, Some(true));
    assert_eq!(snap.received_bytes, server.state.data.len() as u64);
    assert!(snap.sha256.is_some());

    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(bytes.as_slice(), server.state.data.as_slice());
    assert!(!snap.segments.is_empty(), "expected per-lane stats");
    let lane_sum: u64 = snap.segments.iter().map(|lane| lane.total_received).sum();
    assert_eq!(lane_sum, snap.received_bytes, "lane totals must add up");

    let ranged = server
        .state
        .ranges
        .lock()
        .iter()
        .filter(|r| matches!(r, Some((s, _)) if *s > 0))
        .count();
    assert!(ranged >= 1, "expected segmented range requests");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_range_falls_back_to_single_stream() {
    let server = spawn_server(2 * 1024 * 1024, true, 0).await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();

    let url = format!("http://127.0.0.1:{}/file", server.port);
    let id = engine.add(spec(url, dir.path(), 8, None));
    let snap = wait_completed(&mut rx, &engine, &id).await;

    assert_eq!(snap.status, TaskStatus::Completed);
    assert_eq!(snap.supports_range, Some(false));
    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(bytes.as_slice(), server.state.data.as_slice());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_and_resume_do_not_restart() {
    let server = spawn_server(16 * 1024 * 1024, false, 120).await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();

    let url = format!("http://127.0.0.1:{}/file", server.port);
    let id = engine.add(spec(url, dir.path(), 2, None));

    // Wait until some bytes have landed, then pause.
    let mut received = 0;
    for _ in 0..120 {
        if let Some(snap) = engine.snapshot(&id) {
            received = snap.received_bytes;
            if received >= 512 * 1024 {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert!(received > 0, "no progress before pause");
    engine.pause(&id).unwrap();

    tokio::time::sleep(Duration::from_millis(250)).await;
    let paused = engine.snapshot(&id).unwrap();
    assert_eq!(paused.status, TaskStatus::Paused);
    let frozen = paused.received_bytes;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let still = engine.snapshot(&id).unwrap().received_bytes;
    assert!(
        still <= frozen + 256 * 1024,
        "download kept growing after pause: {frozen} -> {still}"
    );

    engine.resume(&id).unwrap();
    let snap = wait_completed(&mut rx, &engine, &id).await;
    assert_eq!(snap.status, TaskStatus::Completed);
    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(bytes.as_slice(), server.state.data.as_slice());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn raising_threads_mid_download_increases_parallelism() {
    let server = spawn_server(16 * 1024 * 1024, false, 150).await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();

    let url = format!("http://127.0.0.1:{}/file", server.port);
    let id = engine.add(spec(url, dir.path(), 2, None));
    tokio::time::sleep(Duration::from_millis(350)).await;
    engine.set_threads(&id, 8).unwrap();
    let _snap = wait_completed(&mut rx, &engine, &id).await;

    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(bytes.as_slice(), server.state.data.as_slice());
    let peak = server.state.max_active.load(Ordering::SeqCst);
    assert!(
        peak >= 3,
        "expected more concurrent connections, got {peak}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn shrinking_threads_mid_download_retires_workers_without_losing_bytes() {
    let total = 16 * 1024 * 1024;
    let server = spawn_slow_server(total, 20).await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();

    let url = format!("http://127.0.0.1:{}/file", server.port);
    let id = engine.add(spec(url, dir.path(), 8, None));

    // 等字节开始落盘
    let mut before = 0u64;
    for _ in 0..200 {
        if let Some(snap) = engine.snapshot(&id) {
            before = snap.received_bytes;
        }
        if before >= 256 * 1024 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(before > 0, "no bytes landed before shrink");

    server.state.track_aborts.store(true, Ordering::SeqCst);
    engine.set_threads(&id, 2).unwrap();

    // 旧 worker 必须在读边界退出：出现被中途掐断的连接，且计数不倒退
    let mut last = before;
    let mut aborted = 0usize;
    for _ in 0..160 {
        if let Some(snap) = engine.snapshot(&id) {
            assert!(
                snap.received_bytes >= last,
                "received_bytes regressed after shrink: {last} -> {}",
                snap.received_bytes
            );
            last = snap.received_bytes;
        }
        aborted = server.state.aborted.load(Ordering::SeqCst);
        if aborted > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        aborted > 0,
        "no connection was cut mid-body after shrink (opened={})",
        server.state.ranges.lock().len()
    );

    let snap = wait_completed(&mut rx, &engine, &id).await;
    assert_eq!(snap.status, TaskStatus::Completed);
    assert_eq!(snap.threads, 2);
    assert_eq!(
        snap.received_bytes, total as u64,
        "byte counter drifted across shrink"
    );
    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(
        bytes.as_slice(),
        server.state.data.as_slice(),
        "merged file differs after shrink"
    );
    let lane_sum: u64 = snap.segments.iter().map(|lane| lane.total_received).sum();
    assert_eq!(lane_sum, snap.received_bytes, "lane totals must add up");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mirrors_serve_both_and_merge() {
    let primary = spawn_server(3 * 1024 * 1024, false, 30).await;
    let mirror = spawn_server(3 * 1024 * 1024, false, 30).await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();
    let mut s = spec(
        format!("http://127.0.0.1:{}/file", primary.port),
        dir.path(),
        3,
        None,
    );
    s.mirrors = vec![format!("http://127.0.0.1:{}/file", mirror.port)];
    let id = engine.add(s);
    let snap = wait_completed(&mut rx, &engine, &id).await;

    assert_eq!(snap.status, TaskStatus::Completed);
    assert_eq!(snap.sources.len(), 2);
    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(bytes.as_slice(), primary.state.data.as_slice());
    let count = |server: &Server| {
        server
            .state
            .ranges
            .lock()
            .iter()
            .filter(|r| matches!(r, Some((start, _)) if *start > 0))
            .count()
    };
    assert!(count(&primary) > 0);
    assert!(count(&mirror) > 0, "mirror should serve at least one range");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn inconsistent_mirror_degrades_to_primary() {
    let primary = spawn_server(2 * 1024 * 1024, false, 0).await;
    let mirror = spawn_server_etag(2 * 1024 * 1024, false, 0, "other-etag").await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();
    let mut s = spec(
        format!("http://127.0.0.1:{}/file", primary.port),
        dir.path(),
        3,
        None,
    );
    s.mirrors = vec![format!("http://127.0.0.1:{}/file", mirror.port)];
    let id = engine.add(s);
    let snap = wait_completed(&mut rx, &engine, &id).await;

    assert_eq!(snap.status, TaskStatus::Completed);
    assert_eq!(snap.sources.len(), 1, "mirror must be dropped");
    let mirror_ranges = mirror
        .state
        .ranges
        .lock()
        .iter()
        .filter(|r| matches!(r, Some((start, _)) if *start > 0))
        .count();
    assert_eq!(mirror_ranges, 0);
    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(bytes.as_slice(), primary.state.data.as_slice());
}

/// 宽松模式（mirror_strict = false）：大小一致但 ETag 不同（CDN/反代重写响应头
/// 的典型情况），镜像应被保留并参与下载，而不是被迫退回单源。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn loose_mirror_tolerates_etag_mismatch() {
    let primary = spawn_server_etag(8 * 1024 * 1024, false, 20, "primary-etag").await;
    let mirror = spawn_server_etag(8 * 1024 * 1024, false, 20, "other-etag").await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();
    let mut s = spec(
        format!("http://127.0.0.1:{}/file", primary.port),
        dir.path(),
        4,
        None,
    );
    s.mirrors = vec![format!("http://127.0.0.1:{}/file", mirror.port)];
    s.mirror_strict = false;
    let id = engine.add(s);
    let snap = wait_completed(&mut rx, &engine, &id).await;

    assert_eq!(snap.status, TaskStatus::Completed);
    assert_eq!(snap.sources.len(), 2, "loose mode must keep the mirror");
    let mirror_bytes = snap
        .sources
        .iter()
        .find(|source| !source.primary)
        .map(|source| source.bytes_fetched)
        .unwrap_or(0);
    assert!(
        mirror_bytes > 0,
        "mirror was kept but never served bytes"
    );
    let bytes = tokio::fs::read(dir.path().join("test.bin")).await.unwrap();
    assert_eq!(bytes.as_slice(), primary.state.data.as_slice());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wrong_hash_marks_failure() {
    let server = spawn_server(512 * 1024, false, 0).await;
    let dir = tempfile::tempdir().unwrap();
    let (engine, mut rx) = make_engine();

    let url = format!("http://127.0.0.1:{}/file", server.port);
    let id = engine.add(spec(url, dir.path(), 2, Some("00".repeat(32))));
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, rx.recv())
            .await
            .expect("timeout")
        {
            Some(EngineEvent::TaskUpserted(snap)) if snap.id == id => {
                if snap.status == TaskStatus::Failed {
                    assert!(snap.error.as_deref().unwrap_or("").contains("SHA-256"));
                    return;
                }
            }
            Some(_) => {}
            None => panic!("channel closed"),
        }
    }
}
