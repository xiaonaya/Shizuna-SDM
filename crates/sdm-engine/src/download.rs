use crate::engine::Inner;
use crate::parts;
use crate::probe::{apply_headers, RequestContext};
use crate::task::{Active, Task};
use crate::types::{EngineEvent, TaskStatus};
use crate::util::now_ms;
use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::header::RANGE;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::fs::{self, OpenOptions};
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

struct LaneGuard {
    task: Arc<Task>,
    lane: u32,
}

impl Drop for LaneGuard {
    fn drop(&mut self) {
        self.task.release_lane(self.lane);
    }
}

#[derive(Debug, Clone)]
pub(crate) enum DownloadOutcome {
    Completed,
    Paused,
    Cancelled,
    Failed(String),
    RangeFallback,
}

pub(crate) struct Queue {
    parts: Mutex<VecDeque<(u64, u64)>>,
    notify: Notify,
    done: AtomicBool,
    waiting: AtomicUsize,
    live: AtomicUsize,
}

impl Queue {
    fn new(parts: Vec<(u64, u64)>) -> Self {
        Self {
            parts: Mutex::new(parts.into()),
            notify: Notify::new(),
            done: AtomicBool::new(false),
            waiting: AtomicUsize::new(0),
            live: AtomicUsize::new(0),
        }
    }

    fn try_pop(&self) -> Option<(u64, u64)> {
        self.parts.lock().pop_front()
    }

    fn push(&self, part: (u64, u64)) {
        if part.1 > part.0 {
            self.parts.lock().push_back(part);
            self.notify.notify_waiters();
        }
    }

    /// Wait up to 250ms for new work. Returns false when the queue is stopped
    /// or the run was cancelled. The short wait lets workers observe thread
    /// retirement and pause flags without a dedicated wakeup.
    async fn wait(&self, run: &CancellationToken) -> bool {
        self.waiting.fetch_add(1, Ordering::SeqCst);
        tokio::select! {
            _ = self.notify.notified() => {}
            _ = run.cancelled() => {}
            _ = tokio::time::sleep(Duration::from_millis(250)) => {}
        }
        self.waiting.fetch_sub(1, Ordering::SeqCst);
        !run.is_cancelled() && !self.done.load(Ordering::SeqCst)
    }

    fn stop(&self) {
        self.done.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    fn is_finished(&self) -> bool {
        if !self.parts.lock().is_empty() {
            return false;
        }
        let live = self.live.load(Ordering::SeqCst);
        let waiting = self.waiting.load(Ordering::SeqCst);
        live == 0 || waiting >= live
    }
}

fn take_retire(task: &Task) -> bool {
    let mut current = task.retire_budget.load(Ordering::SeqCst);
    loop {
        if current == 0 {
            return false;
        }
        match task.retire_budget.compare_exchange(
            current,
            current - 1,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => return true,
            Err(actual) => current = actual,
        }
    }
}

async fn cancel_sleep(run: &CancellationToken, duration: Duration) {
    tokio::select! {
        _ = tokio::time::sleep(duration) => {}
        _ = run.cancelled() => {}
    }
}

async fn request_range(
    inner: &Inner,
    task: &Task,
    url: &str,
    start: u64,
    end: u64,
) -> Result<reqwest::Response, reqwest::Error> {
    let default_ua = inner.cfg.read().user_agent.clone();
    let ua = task.spec.user_agent.clone().unwrap_or(default_ua);
    let ctx = RequestContext {
        user_agent: &ua,
        cookie: task.spec.cookie.as_deref(),
        referer: task.spec.referer.as_deref(),
    };
    apply_headers(inner.client.get(url), &ctx)
        .header(RANGE, format!("bytes={start}-{}", end.saturating_sub(1)))
        .send()
        .await
}

async fn worker(
    inner: Arc<Inner>,
    task: Arc<Task>,
    queue: Arc<Queue>,
    run: CancellationToken,
) -> Result<(), String> {
    queue.live.fetch_add(1, Ordering::SeqCst);
    let lane = task.claim_lane();
    let result = worker_loop(&inner, &task, &queue, &run, lane).await;
    task.release_lane(lane);
    queue.live.fetch_sub(1, Ordering::SeqCst);
    queue.notify.notify_waiters();
    result
}

async fn worker_loop(
    inner: &Arc<Inner>,
    task: &Arc<Task>,
    queue: &Arc<Queue>,
    run: &CancellationToken,
    lane: u32,
) -> Result<(), String> {
    loop {
        if run.is_cancelled() || task.is_cancelled() {
            return Ok(());
        }
        if take_retire(task) {
            return Ok(());
        }
        let part = loop {
            if run.is_cancelled() || task.is_cancelled() {
                return Ok(());
            }
            if take_retire(task) {
                return Ok(());
            }
            if let Some(part) = queue.try_pop() {
                break part;
            }
            if !queue.wait(run).await {
                return Ok(());
            }
        };
        if part.1 <= part.0 {
            continue;
        }
        download_part(inner, task, queue, run, lane, part.0, part.1).await?;
    }
}

async fn download_part(
    inner: &Arc<Inner>,
    task: &Arc<Task>,
    queue: &Arc<Queue>,
    run: &CancellationToken,
    lane: u32,
    start: u64,
    end: u64,
) -> Result<(), String> {
    let dir = task.part_dir.lock().clone();
    let part_path = parts::part_file(&dir, start);
    let existing = fs::metadata(&part_path).await.map(|m| m.len()).unwrap_or(0);
    let cursor = start + existing.min(end - start);
    if cursor >= end {
        return Ok(());
    }

    let active = Arc::new(Active::new(lane, start, end, cursor));
    task.active.lock().push(active.clone());
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&part_path)
        .await
        .map_err(|e| format!("open part file: {e}"))?;

    let result = async {
        let mut attempts = 0u32;
        loop {
            if run.is_cancelled() || task.is_cancelled() {
                break;
            }
            if take_retire(task) {
                let cur = active.cursor.load(Ordering::Relaxed);
                let tail = active.end.load(Ordering::Relaxed);
                if cur < tail {
                    queue.push((cur, tail));
                }
                break;
            }

            let cur = active.cursor.load(Ordering::Relaxed);
            let end_now = active.end.load(Ordering::Relaxed);
            if cur >= end_now {
                break;
            }

            let (source_index, source_url) = task.pick_source();
            let resp = match request_range(inner, task, &source_url, cur, end_now).await {
                Ok(resp) => resp,
                Err(err) => {
                    task.report_source_failure(source_index);
                    attempts += 1;
                    if attempts > 5 {
                        return Err(format!("request failed: {err}"));
                    }
                    cancel_sleep(run, crate::retry::backoff(attempts)).await;
                    continue;
                }
            };

            let status = resp.status();
            match status.as_u16() {
                206 => {
                    task.report_source_success(source_index);
                    let mut stream = resp.bytes_stream();
                    let mut stream_error = false;
                    while let Some(item) = stream.next().await {
                        if run.is_cancelled() || task.is_cancelled() {
                            return Ok(());
                        }
                        if take_retire(task) {
                            let cur = active.cursor.load(Ordering::Relaxed);
                            let tail = active.end.load(Ordering::Relaxed);
                            if cur < tail {
                                queue.push((cur, tail));
                            }
                            return Ok(());
                        }
                        let bytes = match item {
                            Ok(bytes) => bytes,
                            Err(_) => {
                                stream_error = true;
                                break;
                            }
                        };
                        let cur = active.cursor.load(Ordering::Relaxed);
                        let end_now = active.end.load(Ordering::Relaxed);
                        if cur >= end_now {
                            break;
                        }
                        let allowed = ((end_now - cur) as usize).min(bytes.len());
                        if allowed == 0 {
                            break;
                        }
                        if !inner.limiter.acquire(allowed as u64, run).await {
                            return Ok(());
                        }
                        if let Err(err) = file.write_all(&bytes[..allowed]).await {
                            let _ = file.set_len(cur - start).await;
                            return Err(format!("write failed: {err}"));
                        }
                        let new_cursor = cur + allowed as u64;
                        active.cursor.store(new_cursor, Ordering::Relaxed);
                        task.received.fetch_add(allowed as u64, Ordering::Relaxed);
                        task.add_lane_bytes(lane, allowed as u64);
                        task.add_source_bytes(source_index, allowed as u64);
                        attempts = 0;
                    }

                    if run.is_cancelled() || task.is_cancelled() {
                        break;
                    }
                    if active.cursor.load(Ordering::Relaxed) >= active.end.load(Ordering::Relaxed) {
                        break;
                    }
                    if stream_error {
                        task.report_source_failure(source_index);
                    }
                    attempts += 1;
                    if attempts > 5 {
                        return Err(if stream_error {
                            "stream interrupted repeatedly".to_string()
                        } else {
                            "connection closed before part completed".to_string()
                        });
                    }
                    cancel_sleep(run, crate::retry::backoff(attempts)).await;
                }
                200 => {
                    if source_index == 0 {
                        task.range_broken.store(true, Ordering::SeqCst);
                        return Err("server ignored Range".to_string());
                    }
                    task.report_source_failure(source_index);
                    attempts += 1;
                    if attempts > 5 {
                        return Err("mirror ignored Range".to_string());
                    }
                    cancel_sleep(run, crate::retry::backoff(attempts)).await;
                }
                416 => {
                    task.report_source_failure(source_index);
                    let total = task.total_opt().unwrap_or(0);
                    if active.cursor.load(Ordering::Relaxed) >= total {
                        break;
                    }
                    return Err(format!(
                        "range not satisfiable at {}",
                        active.cursor.load(Ordering::Relaxed)
                    ));
                }
                _ => {
                    task.report_source_failure(source_index);
                    let wait = crate::retry::retry_after(resp.headers())
                        .unwrap_or_else(|| crate::retry::backoff(attempts));
                    attempts += 1;
                    if attempts > 5 {
                        return Err(format!("HTTP {status}"));
                    }
                    cancel_sleep(run, wait).await;
                }
            }
        }
        file.flush().await.map_err(|e| format!("flush: {e}"))?;
        Ok::<(), String>(())
    }
    .await;

    active.running.store(false, Ordering::Relaxed);
    task.active.lock().retain(|a| !Arc::ptr_eq(a, &active));
    result
}

pub(crate) async fn download_range(
    inner: Arc<Inner>,
    task: Arc<Task>,
    run: CancellationToken,
) -> DownloadOutcome {
    let Some(total) = task.total_opt() else {
        return DownloadOutcome::Failed("server did not report a size".to_string());
    };
    if total == 0 {
        return finish_range(inner, task, run, 0).await;
    }

    let dir = task.part_dir.lock().clone();
    if let Err(err) = fs::create_dir_all(&dir).await {
        return DownloadOutcome::Failed(format!("create part dir: {err}"));
    }

    let files = match parts::scan_files(&dir).await {
        Ok(files) => files,
        Err(err) => return DownloadOutcome::Failed(format!("scan parts: {err}")),
    };
    let covered = parts::coverage(&files);
    let received = parts::covered_bytes(&covered).min(total);
    task.received.store(received, Ordering::SeqCst);

    let chunk = parts::chunk_size(total, task.threads_target.load(Ordering::Relaxed));
    let holes = parts::gaps(&covered, total, chunk);
    if holes.is_empty() {
        return finish_range(inner, task, run, total).await;
    }
    task.parts.store(holes.len() as u32, Ordering::Relaxed);
    task.mark_dirty();

    let queue = Arc::new(Queue::new(holes));
    let mut set: JoinSet<Result<(), String>> = JoinSet::new();
    let mut spawned = 0u32;
    let target = task.threads_target.load(Ordering::Relaxed).clamp(1, 32) as u32;
    for _ in 0..target {
        let inner2 = inner.clone();
        let task2 = task.clone();
        let queue2 = queue.clone();
        let run2 = run.clone();
        set.spawn(async move { worker(inner2, task2, queue2, run2).await });
    }
    spawned += target;

    let mut fatal: Option<String> = None;
    loop {
        tokio::select! {
            _ = run.cancelled() => {
                queue.stop();
                break;
            }
            _ = task.cancel.cancelled() => {
                queue.stop();
                break;
            }
            _ = task.reconfig.notified() => {
                let desired = task.threads_target.load(Ordering::Relaxed).clamp(1, 32) as u32;
                if desired > spawned {
                    for _ in 0..(desired - spawned) {
                        let inner2 = inner.clone();
                        let task2 = task.clone();
                        let queue2 = queue.clone();
                        let run2 = run.clone();
                        set.spawn(async move { worker(inner2, task2, queue2, run2).await });
                    }
                    spawned = desired;
                } else if desired < spawned {
                    task.retire_budget
                        .fetch_add((spawned - desired) as usize, Ordering::SeqCst);
                    spawned = desired;
                    queue.notify.notify_waiters();
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(120)) => {
                if queue.is_finished() || fatal.is_some() {
                    queue.stop();
                    break;
                }
            }
            joined = set.join_next(), if !set.is_empty() => {
                match joined {
                    Some(Ok(Err(err))) => {
                        fatal = Some(err);
                        queue.stop();
                        break;
                    }
                    Some(Err(err)) if !err.is_cancelled() => {
                        fatal = Some(format!("worker crashed: {err}"));
                        queue.stop();
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    queue.stop();
    if run.is_cancelled() || task.is_cancelled() {
        set.abort_all();
    }
    while set.join_next().await.is_some() {}

    // Workers can be aborted mid-write; trim each part back to the last
    // confirmed cursor so a resume never trusts torn tail bytes.
    if run.is_cancelled() || task.is_cancelled() {
        let checkpoints: Vec<(u64, u64)> = task
            .active
            .lock()
            .iter()
            .map(|a| (a.start, a.cursor.load(Ordering::Relaxed)))
            .collect();
        for (start, cursor) in checkpoints {
            let path = parts::part_file(&dir, start);
            if let Ok(file) = OpenOptions::new().write(true).open(&path).await {
                let _ = file.set_len(cursor.saturating_sub(start)).await;
            }
        }
    }
    task.clear_active();

    if task.is_cancelled() {
        return DownloadOutcome::Cancelled;
    }
    if run.is_cancelled() {
        return DownloadOutcome::Paused;
    }
    if task.range_broken.load(Ordering::SeqCst) {
        return DownloadOutcome::RangeFallback;
    }
    if let Some(err) = fatal {
        return DownloadOutcome::Failed(err);
    }

    let files = match parts::scan_files(&dir).await {
        Ok(files) => files,
        Err(err) => return DownloadOutcome::Failed(format!("rescan parts: {err}")),
    };
    let covered = parts::coverage(&files);
    if covered != vec![(0, total)] {
        return DownloadOutcome::Failed("temporary parts are incomplete".to_string());
    }

    finish_range(inner, task, run, total).await
}

async fn finish_range(
    inner: Arc<Inner>,
    task: Arc<Task>,
    run: CancellationToken,
    total: u64,
) -> DownloadOutcome {
    task.set_status(TaskStatus::Merging);
    inner.emit(EngineEvent::TaskUpserted(task.snapshot()));

    let dir = task.part_dir.lock().clone();
    let final_path = task.save_path.lock().clone();
    if total == 0 {
        if let Err(err) = fs::write(&final_path, []).await {
            return DownloadOutcome::Failed(format!("create empty file: {err}"));
        }
        task.received.store(0, Ordering::SeqCst);
        task.parts.store(0, Ordering::Relaxed);
        return finalize(inner, task, run, final_path, 0).await;
    }
    if let Err(err) = parts::merge(&dir, &final_path, total).await {
        return DownloadOutcome::Failed(format!("merge failed: {err}"));
    }

    task.received.store(total, Ordering::SeqCst);
    task.parts.store(0, Ordering::Relaxed);
    finalize(inner, task, run, final_path, total).await
}

pub(crate) async fn download_single(
    inner: Arc<Inner>,
    task: Arc<Task>,
    run: CancellationToken,
) -> DownloadOutcome {
    if !task.warned_single.swap(true, Ordering::Relaxed) {
        inner.emit(EngineEvent::Warning {
            id: task.id.clone(),
            message: "服务器不支持分段（或未返回文件大小），已切换为单线程下载".to_string(),
        });
    }

    let final_path = task.save_path.lock().clone();
    let mut tmp_os = final_path.as_os_str().to_owned();
    tmp_os.push(".sdm-download");
    let tmp_path = PathBuf::from(tmp_os);
    let _ = fs::remove_file(&tmp_path).await;

    task.received.store(0, Ordering::SeqCst);
    task.parts.store(1, Ordering::Relaxed);

    let lane = task.claim_lane();
    let _lane_guard = LaneGuard {
        task: task.clone(),
        lane,
    };

    let default_ua = inner.cfg.read().user_agent.clone();
    let ua = task.spec.user_agent.clone().unwrap_or(default_ua);
    let ctx = RequestContext {
        user_agent: &ua,
        cookie: task.spec.cookie.as_deref(),
        referer: task.spec.referer.as_deref(),
    };

    let mut attempts = 0u32;
    loop {
        if run.is_cancelled() || task.is_cancelled() {
            return if task.is_cancelled() {
                DownloadOutcome::Cancelled
            } else {
                DownloadOutcome::Paused
            };
        }

        let resp = match apply_headers(inner.client.get(&task.spec.url), &ctx)
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => resp,
            Ok(resp) => {
                attempts += 1;
                if attempts > 5 {
                    return DownloadOutcome::Failed(format!("HTTP {}", resp.status()));
                }
                cancel_sleep(&run, crate::retry::backoff(attempts)).await;
                continue;
            }
            Err(err) => {
                attempts += 1;
                if attempts > 5 {
                    return DownloadOutcome::Failed(format!("request failed: {err}"));
                }
                cancel_sleep(&run, crate::retry::backoff(attempts)).await;
                continue;
            }
        };

        if let Some(len) = resp.content_length() {
            task.set_total(Some(len));
        }
        let total = task.total_opt();
        task.received.store(0, Ordering::SeqCst);
        let mut file = match OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp_path)
            .await
        {
            Ok(file) => file,
            Err(err) => return DownloadOutcome::Failed(format!("open temp file: {err}")),
        };

        let mut stream = resp.bytes_stream();
        let mut failed = None;
        while let Some(item) = stream.next().await {
            if run.is_cancelled() || task.is_cancelled() {
                let _ = file.flush().await;
                return if task.is_cancelled() {
                    DownloadOutcome::Cancelled
                } else {
                    DownloadOutcome::Paused
                };
            }
            let bytes = match item {
                Ok(bytes) => bytes,
                Err(err) => {
                    failed = Some(err.to_string());
                    break;
                }
            };
            if !inner.limiter.acquire(bytes.len() as u64, &run).await {
                return DownloadOutcome::Paused;
            }
            if let Err(err) = file.write_all(&bytes).await {
                return DownloadOutcome::Failed(format!("write failed: {err}"));
            }
            task.received
                .fetch_add(bytes.len() as u64, Ordering::Relaxed);
            task.add_lane_bytes(lane, bytes.len() as u64);
            task.add_source_bytes(0, bytes.len() as u64);
        }
        let _ = file.flush().await;

        if let Some(err) = failed {
            attempts += 1;
            if attempts > 5 {
                return DownloadOutcome::Failed(format!("stream interrupted: {err}"));
            }
            cancel_sleep(&run, crate::retry::backoff(attempts)).await;
            continue;
        }

        let size = match fs::metadata(&tmp_path).await {
            Ok(meta) => meta.len(),
            Err(err) => return DownloadOutcome::Failed(format!("temp file: {err}")),
        };
        if let Some(total) = total {
            if size != total {
                attempts += 1;
                if attempts > 5 {
                    return DownloadOutcome::Failed("downloaded size does not match".to_string());
                }
                cancel_sleep(&run, crate::retry::backoff(attempts)).await;
                continue;
            }
        } else {
            task.set_total(Some(size));
        }

        if let Err(err) = fs::rename(&tmp_path, &final_path).await {
            if final_path.exists() {
                let _ = fs::remove_file(&final_path).await;
                if let Err(err2) = fs::rename(&tmp_path, &final_path).await {
                    return DownloadOutcome::Failed(format!("rename: {err} / {err2}"));
                }
            } else {
                return DownloadOutcome::Failed(format!("rename: {err}"));
            }
        }
        return finalize(inner, task, run, final_path, size).await;
    }
}

async fn finalize(
    inner: Arc<Inner>,
    task: Arc<Task>,
    _run: CancellationToken,
    path: PathBuf,
    total: u64,
) -> DownloadOutcome {
    if task.is_cancelled() {
        return DownloadOutcome::Cancelled;
    }
    let (hash_enabled, limit) = {
        let cfg = inner.cfg.read();
        (cfg.hash_after_complete, cfg.hash_size_limit)
    };
    let expected = task.expected_sha.clone();
    let should_hash = hash_enabled && (expected.is_some() || total <= limit);

    if should_hash {
        task.set_status(TaskStatus::Verifying);
        inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
        match crate::hash::sha256_file(path.clone()).await {
            Ok(digest) => {
                if let Some(want) = &expected {
                    if !digest.eq_ignore_ascii_case(want) {
                        let msg = "SHA-256 校验失败".to_string();
                        task.set_error(msg.clone());
                        return DownloadOutcome::Failed(msg);
                    }
                }
                *task.sha256.lock() = Some(digest);
            }
            Err(err) => {
                if expected.is_some() {
                    let msg = format!("hash failed: {err}");
                    task.set_error(msg.clone());
                    return DownloadOutcome::Failed(msg);
                }
                task.sha_skipped.store(true, Ordering::Relaxed);
            }
        }
    } else {
        task.sha_skipped.store(true, Ordering::Relaxed);
    }

    task.set_total(Some(total));
    task.received.store(total, Ordering::SeqCst);
    task.parts.store(0, Ordering::Relaxed);
    // Very small files can finish between 250ms samples; derive an effective
    // average from wall time so the UI never shows an empty peak/average.
    if task.avg_bps.load(Ordering::Relaxed) == 0 {
        let elapsed = task
            .download_started
            .lock()
            .map(|started| started.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        if elapsed > 0.05 {
            task.avg_bps
                .store((total as f64 / elapsed) as u64, Ordering::Relaxed);
        }
    }
    if task.peak_bps.load(Ordering::Relaxed) == 0 {
        let avg = task.avg_bps.load(Ordering::Relaxed);
        if avg > 0 {
            task.peak_bps.store(avg, Ordering::Relaxed);
        }
    }
    *task.completed_at_ms.lock() = Some(now_ms());
    task.set_status(TaskStatus::Completed);
    inner.emit(EngineEvent::Completed(task.snapshot()));
    DownloadOutcome::Completed
}
