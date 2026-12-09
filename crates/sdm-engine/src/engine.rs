use crate::download::{download_range, download_single, DownloadOutcome};
use crate::parts;
use crate::probe::{probe, RequestContext};
use crate::task::Task;
use crate::throttle::TokenBucket;
use crate::types::{
    recommend_threads, DownloadSpec, EngineConfig, EngineError, EngineEvent, ProbeResult,
    RestoredTask, TaskId, TaskSnapshot, TaskStatus,
};
use crate::util::{part_dir_for, sanitize_filename, unique_path};
use parking_lot::{Mutex, RwLock};
use reqwest::Client;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::Notify;
use tokio::time::interval;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub(crate) struct Gate {
    limit: Mutex<usize>,
    used: AtomicUsize,
    notify: Notify,
}

impl Gate {
    fn new(limit: usize) -> Self {
        Self {
            limit: Mutex::new(limit.max(1)),
            used: AtomicUsize::new(0),
            notify: Notify::new(),
        }
    }

    async fn acquire(&self, cancel: &CancellationToken) -> bool {
        loop {
            {
                let limit = *self.limit.lock();
                if self.used.load(Ordering::SeqCst) < limit {
                    self.used.fetch_add(1, Ordering::SeqCst);
                    return true;
                }
            }
            tokio::select! {
                _ = self.notify.notified() => {}
                _ = cancel.cancelled() => return false,
            }
        }
    }

    fn release(&self) {
        self.used.fetch_sub(1, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    fn set_limit(&self, limit: usize) {
        *self.limit.lock() = limit.max(1);
        self.notify.notify_waiters();
    }
}

pub(crate) struct Inner {
    pub cfg: RwLock<EngineConfig>,
    pub tasks: Mutex<HashMap<TaskId, Arc<Task>>>,
    pub events: UnboundedSender<EngineEvent>,
    pub client: Client,
    pub gate: Arc<Gate>,
    pub limiter: Arc<TokenBucket>,
    pub handle: Handle,
    pub session_bytes: AtomicU64,
    pub peak_bps: AtomicU64,
    pub active_ms: AtomicU64,
}

impl Inner {
    pub fn emit(&self, event: EngineEvent) {
        let _ = self.events.send(event);
    }
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

/// One process-wide engine runtime. It is intentionally kept in a static so
/// dropping an `Engine` inside an async context never drops a Tokio runtime
/// there (which Tokio forbids). The runtime lives until process exit.
fn runtime_handle() -> Result<Handle, EngineError> {
    static RT: std::sync::OnceLock<std::sync::Mutex<Option<Runtime>>> = std::sync::OnceLock::new();
    let cell = RT.get_or_init(|| std::sync::Mutex::new(None));
    let mut guard = cell
        .lock()
        .map_err(|_| EngineError::Runtime("runtime lock poisoned".into()))?;
    if let Some(rt) = guard.as_ref() {
        return Ok(rt.handle().clone());
    }
    let rt = Builder::new_multi_thread()
        .worker_threads(4)
        .thread_name("sdm-engine")
        .enable_all()
        .build()
        .map_err(|e| EngineError::Runtime(e.to_string()))?;
    let handle = rt.handle().clone();
    *guard = Some(rt);
    Ok(handle)
}

impl Engine {
    pub fn new(
        cfg: EngineConfig,
        events: UnboundedSender<EngineEvent>,
    ) -> Result<Self, EngineError> {
        let handle = runtime_handle()?;

        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::limited(10))
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .pool_max_idle_per_host(32)
            .build()
            .map_err(|e| EngineError::Runtime(e.to_string()))?;

        let inner = Arc::new(Inner {
            cfg: RwLock::new(cfg.clone()),
            tasks: Mutex::new(HashMap::new()),
            events,
            client,
            gate: Arc::new(Gate::new(cfg.max_concurrent)),
            limiter: Arc::new(TokenBucket::new(cfg.global_limit_bps)),
            handle: handle.clone(),
            session_bytes: AtomicU64::new(0),
            peak_bps: AtomicU64::new(0),
            active_ms: AtomicU64::new(0),
        });

        let engine = Self {
            inner: inner.clone(),
        };
        let tick_inner = inner.clone();
        handle.spawn(async move { ticker(tick_inner).await });
        Ok(engine)
    }

    pub fn try_add(&self, spec: DownloadSpec) -> Result<TaskId, EngineError> {
        let parsed =
            url::Url::parse(&spec.url).map_err(|e| EngineError::InvalidUrl(e.to_string()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(EngineError::InvalidUrl(
                "only http/https is supported".into(),
            ));
        }
        if !(1..=32).contains(&spec.threads) {
            return Err(EngineError::InvalidThreads);
        }
        std::fs::create_dir_all(&spec.save_dir)?;

        let id = Uuid::new_v4().simple().to_string();
        let task = Arc::new(Task::new(id.clone(), spec));
        self.inner.tasks.lock().insert(id.clone(), task.clone());
        self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
        let inner = self.inner.clone();
        self.inner.handle.spawn(async move {
            supervisor(inner, task).await;
        });
        Ok(id)
    }

    pub fn add(&self, mut spec: DownloadSpec) -> TaskId {
        spec.threads = spec.threads.clamp(1, 32);
        match self.try_add(spec.clone()) {
            Ok(id) => id,
            Err(err) => {
                // Keep the UI contract "add always yields a task": surface the
                // validation error as a failed card the user can inspect/dismiss.
                let id = Uuid::new_v4().simple().to_string();
                let task = Arc::new(Task::new(id.clone(), spec));
                task.set_error(err.to_string());
                task.set_status(TaskStatus::Failed);
                self.inner.tasks.lock().insert(id.clone(), task.clone());
                self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                id
            }
        }
    }

    pub fn pause(&self, id: &str) -> Result<(), EngineError> {
        let task = self.task(id)?;
        let status = task.status();
        if status.is_terminal() || matches!(status, TaskStatus::Merging | TaskStatus::Verifying) {
            return Ok(());
        }
        task.pause_requested.store(true, Ordering::SeqCst);
        task.interrupt.lock().cancel();
        task.set_status(TaskStatus::Paused);
        task.reset_speed();
        task.clear_active();
        self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
        Ok(())
    }

    pub fn resume(&self, id: &str) -> Result<(), EngineError> {
        let task = self.task(id)?;
        let status = task.status();
        if matches!(status, TaskStatus::Paused | TaskStatus::Failed) {
            task.pause_requested.store(false, Ordering::SeqCst);
            task.clear_error();
            if status == TaskStatus::Failed {
                // Re-probe from scratch. Existing part files (if any) are
                // reused by the filename/part-dir probe path.
                task.probed.store(false, Ordering::SeqCst);
                task.range_broken.store(false, Ordering::SeqCst);
                task.received.store(0, Ordering::SeqCst);
                task.set_total(None);
                task.parts.store(0, Ordering::SeqCst);
                task.reset_lanes();
            }
            task.set_status(TaskStatus::Queued);
            task.mark_dirty();
            self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
            task.wake.notify_waiters();
        }
        Ok(())
    }

    pub fn cancel(&self, id: &str, delete_parts: bool) -> Result<(), EngineError> {
        let task = self.task(id)?;
        task.cancel.cancel();
        task.interrupt.lock().cancel();
        if delete_parts {
            task.purge_parts.store(true, Ordering::SeqCst);
        }
        task.set_status(TaskStatus::Cancelled);
        task.reset_speed();
        task.clear_active();
        self.inner.tasks.lock().remove(id);
        self.inner.emit(EngineEvent::TaskRemoved(id.to_string()));
        Ok(())
    }

    pub fn set_threads(&self, id: &str, threads: u8) -> Result<(), EngineError> {
        if !(1..=32).contains(&threads) {
            return Err(EngineError::InvalidThreads);
        }
        let task = self.task(id)?;
        task.threads_target.store(threads, Ordering::SeqCst);
        task.mark_dirty();
        task.reconfig.notify_waiters();
        self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
        Ok(())
    }

    pub fn set_global_limit(&self, bps: Option<u64>) {
        self.inner.limiter.set_rate(bps);
        self.inner.cfg.write().global_limit_bps = bps;
    }

    pub fn set_max_concurrent(&self, n: usize) {
        let n = n.clamp(1, 16);
        self.inner.gate.set_limit(n);
        self.inner.cfg.write().max_concurrent = n;
    }

    pub fn pause_all(&self) {
        let ids: Vec<String> = self.inner.tasks.lock().keys().cloned().collect();
        for id in ids {
            let _ = self.pause(&id);
        }
    }

    pub fn resume_all(&self) {
        let ids: Vec<String> = self.inner.tasks.lock().keys().cloned().collect();
        for id in ids {
            let _ = self.resume(&id);
        }
    }

    pub fn snapshot(&self, id: &str) -> Option<TaskSnapshot> {
        self.inner.tasks.lock().get(id).map(|t| t.snapshot())
    }

    pub fn snapshots(&self) -> Vec<TaskSnapshot> {
        let mut items: Vec<TaskSnapshot> = self
            .inner
            .tasks
            .lock()
            .values()
            .map(|t| t.snapshot())
            .collect();
        items.sort_by_key(|t| std::cmp::Reverse(t.created_at_ms));
        items
    }

    /// Rehydrate tasks from the persisted store. Non-terminal tasks come back
    /// as Paused; completed tasks are visible immediately without a supervisor.
    pub fn restore(&self, items: Vec<RestoredTask>) {
        for item in items {
            if item.status == TaskStatus::Cancelled {
                continue;
            }
            let task = Arc::new(Task::new(item.id.clone(), item.spec.clone()));
            task.restore_meta(
                item.filename,
                item.save_path,
                item.total,
                item.received,
                item.sha256,
                item.error,
                item.created_at_ms,
                item.completed_at_ms,
            );
            match item.status {
                TaskStatus::Completed => {
                    task.probed.store(true, Ordering::SeqCst);
                    task.set_status(TaskStatus::Completed);
                    self.inner
                        .tasks
                        .lock()
                        .insert(item.id.clone(), task.clone());
                    self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                }
                TaskStatus::Failed => {
                    task.probed.store(false, Ordering::SeqCst);
                    task.set_status(TaskStatus::Failed);
                    self.inner
                        .tasks
                        .lock()
                        .insert(item.id.clone(), task.clone());
                    self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                    let inner = self.inner.clone();
                    self.inner.handle.spawn(async move {
                        supervisor(inner, task).await;
                    });
                }
                _ => {
                    task.probed.store(false, Ordering::SeqCst);
                    task.set_status(TaskStatus::Paused);
                    self.inner
                        .tasks
                        .lock()
                        .insert(item.id.clone(), task.clone());
                    self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                    let inner = self.inner.clone();
                    self.inner.handle.spawn(async move {
                        supervisor(inner, task).await;
                    });
                }
            }
        }
    }

    /// Update the final path after automatic categorization, keeping the task
    /// id and all statistics stable.
    pub fn relocate(&self, id: &str, new_path: std::path::PathBuf) -> Result<(), EngineError> {
        let task = self.task(id)?;
        let filename = new_path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| task.filename.lock().clone());
        *task.filename.lock() = filename;
        *task.part_dir.lock() = part_dir_for(&new_path);
        *task.save_path.lock() = new_path;
        task.mark_dirty();
        self.inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
        Ok(())
    }

    pub async fn probe(&self, url: &str) -> Result<ProbeResult, EngineError> {
        let parsed = url::Url::parse(url).map_err(|e| EngineError::InvalidUrl(e.to_string()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(EngineError::InvalidUrl(
                "only http/https is supported".into(),
            ));
        }
        let ua = self.inner.cfg.read().user_agent.clone();
        let ctx = RequestContext {
            user_agent: &ua,
            cookie: None,
            referer: None,
        };
        let out = probe(&self.inner.client, url, &ctx).await?;
        let filename = sanitize_filename(&out.filename);
        let warning = if out.supports_range {
            if out.total.is_none() {
                Some("服务器未返回文件大小，只能单线程下载".to_string())
            } else {
                None
            }
        } else {
            Some("服务器不支持 Range，将使用单线程下载".to_string())
        };
        Ok(ProbeResult {
            final_url: out.final_url,
            filename,
            total_bytes: out.total,
            supports_range: out.supports_range,
            content_type: out.content_type,
            recommended_threads: recommend_threads(out.total, out.supports_range),
            warning,
        })
    }

    fn task(&self, id: &str) -> Result<Arc<Task>, EngineError> {
        self.inner
            .tasks
            .lock()
            .get(id)
            .cloned()
            .ok_or(EngineError::NotFound)
    }

    pub fn shutdown(&self) {
        let tasks: Vec<Arc<Task>> = self.inner.tasks.lock().values().cloned().collect();
        for task in tasks {
            task.cancel.cancel();
            task.interrupt.lock().cancel();
        }
    }
}

fn mirror_compatible(
    primary: &crate::probe::ProbeOutcome,
    mirror: &crate::probe::ProbeOutcome,
    strict: bool,
) -> bool {
    // 大小与分段能力是硬条件，宽松模式下也必须满足：
    // 长度不同意味着镜像根本不是同一个文件，混着下一定会拼出坏文件。
    if !mirror.supports_range || primary.total.is_none() || mirror.total != primary.total {
        return false;
    }
    if !strict {
        return true;
    }
    if let (Some(a), Some(b)) = (&primary.etag, &mirror.etag) {
        return a == b;
    }
    if let (Some(a), Some(b)) = (&primary.last_modified, &mirror.last_modified) {
        return a == b;
    }
    false
}

async fn supervisor(inner: Arc<Inner>, task: Arc<Task>) {
    supervisor_loop(inner, task.clone()).await;
    if task.purge_parts.load(Ordering::SeqCst) {
        let dir = task.part_dir.lock().clone();
        parts::remove_parts(&dir).await;
    }
}

async fn supervisor_loop(inner: Arc<Inner>, task: Arc<Task>) {
    loop {
        if task.is_cancelled() {
            return;
        }
        match task.status() {
            TaskStatus::Completed | TaskStatus::Cancelled => return,
            TaskStatus::Paused | TaskStatus::Failed => {
                tokio::select! {
                    _ = task.wake.notified() => {}
                    _ = task.cancel.cancelled() => return,
                }
                continue;
            }
            TaskStatus::Queued => {}
            _ => task.set_status(TaskStatus::Queued),
        }

        if !inner.gate.acquire(&task.cancel).await {
            return;
        }
        if task.is_cancelled() {
            inner.gate.release();
            return;
        }
        if task.status() != TaskStatus::Queued {
            inner.gate.release();
            continue;
        }

        task.set_status(TaskStatus::Probing);
        task.mark_dirty();
        inner.emit(EngineEvent::TaskUpserted(task.snapshot()));

        let run = CancellationToken::new();
        *task.interrupt.lock() = run.clone();
        task.pause_requested.store(false, Ordering::SeqCst);

        if !task.probed.load(Ordering::Relaxed) {
            let ua = task
                .spec
                .user_agent
                .clone()
                .unwrap_or_else(|| inner.cfg.read().user_agent.clone());
            let ctx = RequestContext {
                user_agent: &ua,
                cookie: task.spec.cookie.as_deref(),
                referer: task.spec.referer.as_deref(),
            };
            let result = tokio::select! {
                _ = run.cancelled() => {
                    inner.gate.release();
                    if task.is_cancelled() { return; }
                    task.set_status(TaskStatus::Paused);
                    task.reset_speed();
                    inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                    continue;
                }
                _ = task.cancel.cancelled() => {
                    inner.gate.release();
                    return;
                }
                result = probe(&inner.client, &task.spec.url, &ctx) => result,
            };
            match result {
                Ok(out) => {
                    let mut mirrors = Vec::new();
                    let mut mismatch = false;
                    for mirror in &task.spec.mirrors {
                        if mirror.trim().is_empty() || mirror == &task.spec.url {
                            continue;
                        }
                        if run.is_cancelled() || task.is_cancelled() {
                            break;
                        }
                        let mirror_result = probe(&inner.client, mirror, &ctx).await;
                        match mirror_result {
                            Ok(mirror_out)
                                if mirror_compatible(
                                    &out,
                                    &mirror_out,
                                    task.spec.mirror_strict,
                                ) =>
                            {
                                mirrors.push(mirror.clone());
                            }
                            Ok(_) => mismatch = true,
                            Err(_) => {}
                        }
                    }
                    if mismatch {
                        mirrors.clear();
                        let message = if task.spec.mirror_strict {
                            "镜像文件校验不一致（大小/ETag/Last-Modified），已改用单源"
                        } else {
                            "镜像文件大小不一致，已改用单源"
                        };
                        inner.emit(EngineEvent::Warning {
                            id: task.id.clone(),
                            message: message.to_string(),
                        });
                    }
                    task.set_sources(&mirrors, out.total);
                    let preferred = sanitize_filename(&out.filename);
                    let candidate = task.spec.save_dir.join(&preferred);
                    let path = if part_dir_for(&candidate).exists() {
                        candidate
                    } else {
                        unique_path(&task.spec.save_dir, &preferred)
                    };
                    task.set_probe(&out, preferred, path);
                }
                Err(err) => {
                    inner.gate.release();
                    task.set_error(err.to_string());
                    task.set_status(TaskStatus::Failed);
                    inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                    return;
                }
            }
        }

        if !task.supports_range() && !task.warned_single.swap(true, Ordering::Relaxed) {
            inner.emit(EngineEvent::Warning {
                id: task.id.clone(),
                message: "服务器不支持 Range 分段，已切换为单线程下载".to_string(),
            });
        }

        task.set_status(TaskStatus::Downloading);
        *task.download_started.lock() = Some(Instant::now());
        task.range_broken.store(false, Ordering::Relaxed);
        task.mark_dirty();
        inner.emit(EngineEvent::TaskUpserted(task.snapshot()));

        let mut outcome = if task.supports_range() {
            download_range(inner.clone(), task.clone(), run.clone()).await
        } else {
            download_single(inner.clone(), task.clone(), run.clone()).await
        };

        if matches!(outcome, DownloadOutcome::RangeFallback) {
            let dir = task.part_dir.lock().clone();
            parts::remove_parts(&dir).await;
            task.set_supports_range(false);
            task.range_broken.store(false, Ordering::Relaxed);
            task.received.store(0, Ordering::SeqCst);
            task.reset_lanes();
            task.reset_speed();
            if !task.warned_single.swap(true, Ordering::Relaxed) {
                inner.emit(EngineEvent::Warning {
                    id: task.id.clone(),
                    message: "服务器忽略了 Range 请求，已降级为单线程并重新开始".to_string(),
                });
            }
            outcome = download_single(inner.clone(), task.clone(), run.clone()).await;
        }

        inner.gate.release();

        match outcome {
            DownloadOutcome::Completed => return,
            DownloadOutcome::Cancelled => return,
            DownloadOutcome::Paused => {
                task.set_status(TaskStatus::Paused);
                task.reset_speed();
                task.clear_active();
                inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
            }
            DownloadOutcome::Failed(message) => {
                task.set_error(message);
                task.set_status(TaskStatus::Failed);
                task.reset_speed();
                task.clear_active();
                inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                return;
            }
            DownloadOutcome::RangeFallback => {
                task.set_error("unexpected range fallback");
                task.set_status(TaskStatus::Failed);
                inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
                return;
            }
        }
    }
}

async fn ticker(inner: Arc<Inner>) {
    let mut tick = interval(Duration::from_millis(250));
    let mut seconds = 0u32;
    let mut was_active = false;
    loop {
        tick.tick().await;
        seconds = seconds.wrapping_add(1);

        let tasks: Vec<Arc<Task>> = inner.tasks.lock().values().cloned().collect();
        let mut active = 0u32;
        let mut queued = 0u32;
        let mut speed_sum = 0u64;
        let mut session_bytes = 0u64;

        for task in tasks {
            task.sample_speed();
            let status = task.status();
            if status == TaskStatus::Downloading {
                active += 1;
                speed_sum = speed_sum.saturating_add(task.speed_bps.load(Ordering::Relaxed));
            } else if status.is_active() {
                active += 1;
            }
            if status == TaskStatus::Queued {
                queued += 1;
            }
            session_bytes = session_bytes.saturating_add(task.received.load(Ordering::Relaxed));

            if status.is_active() || task.take_dirty() {
                inner.emit(EngineEvent::TaskUpserted(task.snapshot()));
            }
        }
        inner.session_bytes.store(session_bytes, Ordering::Relaxed);

        if active > 0 {
            inner.active_ms.fetch_add(500, Ordering::Relaxed);
            inner.peak_bps.fetch_max(speed_sum, Ordering::Relaxed);
        }
        let activeish = active > 0 || queued > 0;
        let due = seconds % 2 == 0;
        let should_emit = if activeish {
            due || !was_active
        } else {
            was_active
        };
        if should_emit {
            let elapsed_ms = inner.active_ms.load(Ordering::Relaxed).max(1);
            let avg = (session_bytes as f64 * 1000.0 / elapsed_ms as f64) as u64;
            inner.emit(EngineEvent::Tick {
                aggregate_speed_bps: speed_sum,
                peak_speed_bps: inner.peak_bps.load(Ordering::Relaxed),
                avg_speed_bps: avg,
                active,
                queued,
                received_today: session_bytes,
            });
        }
        was_active = activeish;
    }
}
