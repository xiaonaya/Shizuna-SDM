use crate::probe::ProbeOutcome;
use crate::types::{DownloadSpec, SegmentView, SourceView, TaskSnapshot, TaskStatus};
use crate::util::{now_ms, part_dir_for, sanitize_filename};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::atomic::{
    AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering,
};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

pub(crate) struct Active {
    pub lane: u32,
    pub start: u64,
    pub end: AtomicU64,
    pub cursor: AtomicU64,
    pub running: AtomicBool,
}

impl Active {
    pub fn new(lane: u32, start: u64, end: u64, cursor: u64) -> Self {
        Self {
            lane,
            start,
            end: AtomicU64::new(end),
            cursor: AtomicU64::new(cursor),
            running: AtomicBool::new(true),
        }
    }
}

#[derive(Clone, Default)]
pub struct LaneState {
    pub total: u64,
    pub active: bool,
}

#[derive(Clone)]
pub struct SourceState {
    pub url: String,
    pub host: String,
    pub primary: bool,
    pub healthy: bool,
    pub failures: u32,
    pub bytes: u64,
    pub cooldown_until: Option<Instant>,
}

pub(crate) struct Task {
    pub id: String,
    pub spec: DownloadSpec,
    pub domain: String,
    pub created_at_ms: AtomicI64,
    pub expected_sha: Option<String>,

    status: AtomicU8,
    pub cancel: CancellationToken,
    pub interrupt: Mutex<CancellationToken>,
    pub pause_requested: AtomicBool,
    pub wake: Notify,
    pub reconfig: Notify,
    pub threads_target: AtomicU8,
    pub retire_budget: AtomicUsize,

    pub received: AtomicU64,
    pub total: AtomicU64,
    pub total_known: AtomicBool,
    pub supports_range: AtomicU8, // 0 unknown, 1 yes, 2 no
    pub range_broken: AtomicBool,
    pub speed_bps: AtomicU64,

    pub error: Mutex<Option<String>>,
    pub sha256: Mutex<Option<String>>,
    pub sha_skipped: AtomicBool,
    pub filename: Mutex<String>,
    pub save_path: Mutex<PathBuf>,
    pub part_dir: Mutex<PathBuf>,
    pub content_type: Mutex<Option<String>>,
    pub completed_at_ms: Mutex<Option<i64>>,
    pub active: Mutex<Vec<Arc<Active>>>,
    pub lanes: Mutex<Vec<LaneState>>,
    pub sources: Mutex<Vec<SourceState>>,
    pub source_cursor: AtomicUsize,
    pub peak_bps: AtomicU64,
    pub avg_bps: AtomicU64,
    pub active_ms: AtomicU64,
    pub download_started: Mutex<Option<Instant>>,
    pub parts: AtomicU32,
    pub probed: AtomicBool,
    pub dirty: AtomicBool,
    pub etag: Mutex<Option<String>>,
    pub warned_single: AtomicBool,
    pub purge_parts: AtomicBool,

    last_bytes: AtomicU64,
    last_at: Mutex<Instant>,
    ema: Mutex<f64>,
}

impl Task {
    pub fn new(id: String, spec: DownloadSpec) -> Self {
        let filename = spec
            .filename
            .as_deref()
            .map(sanitize_filename)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                crate::util::filename_from_url(&spec.url).map(|name| sanitize_filename(&name))
            })
            .unwrap_or_else(|| "pending".to_string());
        let save_path = spec.save_dir.join(&filename);
        let part_dir = part_dir_for(&save_path);
        let domain = crate::util::domain_of(&spec.url);
        let threads = spec.threads.clamp(1, 32);
        let expected_sha = spec.expected_sha256.clone();
        Self {
            id,
            domain,
            created_at_ms: AtomicI64::new(now_ms()),
            expected_sha,
            status: AtomicU8::new(TaskStatus::Queued.as_u8()),
            cancel: CancellationToken::new(),
            interrupt: Mutex::new(CancellationToken::new()),
            pause_requested: AtomicBool::new(false),
            wake: Notify::new(),
            reconfig: Notify::new(),
            threads_target: AtomicU8::new(threads),
            retire_budget: AtomicUsize::new(0),
            received: AtomicU64::new(0),
            total: AtomicU64::new(0),
            total_known: AtomicBool::new(false),
            supports_range: AtomicU8::new(0),
            range_broken: AtomicBool::new(false),
            speed_bps: AtomicU64::new(0),
            error: Mutex::new(None),
            sha256: Mutex::new(None),
            sha_skipped: AtomicBool::new(false),
            filename: Mutex::new(filename),
            save_path: Mutex::new(save_path),
            part_dir: Mutex::new(part_dir),
            content_type: Mutex::new(None),
            completed_at_ms: Mutex::new(None),
            active: Mutex::new(Vec::new()),
            lanes: Mutex::new(Vec::new()),
            sources: Mutex::new(vec![SourceState {
                url: spec.url.clone(),
                host: crate::util::domain_of(&spec.url),
                primary: true,
                healthy: true,
                failures: 0,
                bytes: 0,
                cooldown_until: None,
            }]),
            source_cursor: AtomicUsize::new(0),
            peak_bps: AtomicU64::new(0),
            avg_bps: AtomicU64::new(0),
            active_ms: AtomicU64::new(0),
            download_started: Mutex::new(None),
            parts: AtomicU32::new(0),
            probed: AtomicBool::new(false),
            dirty: AtomicBool::new(true),
            etag: Mutex::new(None),
            warned_single: AtomicBool::new(false),
            purge_parts: AtomicBool::new(false),
            spec,
            last_bytes: AtomicU64::new(0),
            last_at: Mutex::new(Instant::now()),
            ema: Mutex::new(0.0),
        }
    }

    pub fn status(&self) -> TaskStatus {
        TaskStatus::from_u8(self.status.load(Ordering::Relaxed))
    }

    pub fn set_status(&self, status: TaskStatus) {
        self.status.store(status.as_u8(), Ordering::Relaxed);
        self.dirty.store(true, Ordering::Relaxed);
        if status != TaskStatus::Downloading {
            self.speed_bps.store(0, Ordering::Relaxed);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Relaxed);
    }

    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }

    pub fn total_opt(&self) -> Option<u64> {
        if self.total_known.load(Ordering::Relaxed) {
            Some(self.total.load(Ordering::Relaxed))
        } else {
            None
        }
    }

    pub fn set_total(&self, total: Option<u64>) {
        match total {
            Some(v) => {
                self.total.store(v, Ordering::Relaxed);
                self.total_known.store(true, Ordering::Relaxed);
            }
            None => self.total_known.store(false, Ordering::Relaxed),
        }
    }

    pub fn supports_range(&self) -> bool {
        self.supports_range.load(Ordering::Relaxed) == 1
    }

    pub fn supports_range_opt(&self) -> Option<bool> {
        match self.supports_range.load(Ordering::Relaxed) {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }

    pub fn set_supports_range(&self, value: bool) {
        self.supports_range
            .store(if value { 1 } else { 2 }, Ordering::Relaxed);
    }

    pub fn set_probe(&self, probe: &ProbeOutcome, filename: String, path: PathBuf) {
        self.set_total(probe.total);
        self.set_supports_range(probe.supports_range);
        // Show the real on-disk name (unique_path may have added " (1)").
        let actual = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or(filename);
        *self.filename.lock() = actual;
        *self.part_dir.lock() = part_dir_for(&path);
        *self.save_path.lock() = path;
        *self.content_type.lock() = probe.content_type.clone();
        *self.etag.lock() = probe.etag.clone();
        self.probed.store(true, Ordering::Relaxed);
        self.mark_dirty();
    }

    pub fn snapshot(&self) -> TaskSnapshot {
        let total = self.total_opt();
        let received = self.received.load(Ordering::Relaxed);
        let speed = self.speed_bps.load(Ordering::Relaxed);
        let eta = match (total, speed) {
            (Some(total), speed) if speed > 0 && total > received => {
                Some((total - received).div_ceil(speed))
            }
            _ => None,
        };

        let segments: Vec<SegmentView> = {
            let active = self.active.lock();
            let lanes = self.lanes.lock();
            let mut out: Vec<SegmentView> = active
                .iter()
                .filter(|a| a.running.load(Ordering::Relaxed))
                .map(|a| {
                    let start = a.start;
                    let cursor = a.cursor.load(Ordering::Relaxed);
                    SegmentView {
                        index: a.lane,
                        start,
                        end: a.end.load(Ordering::Relaxed),
                        received: cursor.saturating_sub(start),
                        total_received: lanes.get(a.lane as usize).map(|l| l.total).unwrap_or(0),
                        active: true,
                    }
                })
                .collect();
            for (index, lane) in lanes.iter().enumerate() {
                if lane.total > 0 && !out.iter().any(|s| s.index == index as u32) {
                    out.push(SegmentView {
                        index: index as u32,
                        start: 0,
                        end: 0,
                        received: 0,
                        total_received: lane.total,
                        active: false,
                    });
                }
            }
            out.truncate(32);
            out
        };

        let sources = self
            .sources
            .lock()
            .iter()
            .map(|source| SourceView {
                url: source.url.clone(),
                host: source.host.clone(),
                primary: source.primary,
                healthy: source.healthy,
                bytes_fetched: source.bytes,
            })
            .collect();

        TaskSnapshot {
            id: self.id.clone(),
            url: self.spec.url.clone(),
            filename: self.filename.lock().clone(),
            save_path: self.save_path.lock().to_string_lossy().to_string(),
            domain: self.domain.clone(),
            content_type: self.content_type.lock().clone(),
            total_bytes: total,
            received_bytes: received,
            speed_bps: speed,
            peak_speed_bps: self.peak_bps.load(Ordering::Relaxed),
            avg_speed_bps: self.avg_bps.load(Ordering::Relaxed),
            eta_secs: eta,
            threads: self.threads_target.load(Ordering::Relaxed),
            active_workers: segments.iter().filter(|segment| segment.active).count() as u8,
            parts: self.parts.load(Ordering::Relaxed),
            status: self.status(),
            supports_range: self.supports_range_opt(),
            error: self.error.lock().clone(),
            sha256: self.sha256.lock().clone(),
            sha256_skipped: self.sha_skipped.load(Ordering::Relaxed),
            segments,
            sources,
            created_at_ms: self.created_at_ms.load(Ordering::Relaxed),
            completed_at_ms: *self.completed_at_ms.lock(),
        }
    }

    /// Called by the ticker every 250ms.
    pub fn sample_speed(&self) {
        let now = Instant::now();
        let bytes = self.received.load(Ordering::Relaxed);
        let mut last_at = self.last_at.lock();
        let dt = now.duration_since(*last_at).as_secs_f64().max(0.001);
        *last_at = now;

        if self.status() != TaskStatus::Downloading {
            self.speed_bps.store(0, Ordering::Relaxed);
            self.last_bytes.store(bytes, Ordering::Relaxed);
            return;
        }

        let prev = self.last_bytes.swap(bytes, Ordering::Relaxed);
        let inst = bytes.saturating_sub(prev) as f64 / dt;
        let mut ema = self.ema.lock();
        *ema = if *ema <= 0.0 {
            inst
        } else {
            *ema * 0.65 + inst * 0.35
        };
        self.speed_bps.store(ema.max(0.0) as u64, Ordering::Relaxed);
        self.peak_bps
            .fetch_max(inst.max(0.0) as u64, Ordering::Relaxed);

        self.active_ms
            .fetch_add((dt * 1000.0) as u64, Ordering::Relaxed);
        let elapsed_ms = self.active_ms.load(Ordering::Relaxed).max(1);
        let avg = (bytes as f64 * 1000.0 / elapsed_ms as f64) as u64;
        self.avg_bps.store(avg, Ordering::Relaxed);
    }

    pub fn reset_speed(&self) {
        self.speed_bps.store(0, Ordering::Relaxed);
        *self.ema.lock() = 0.0;
        self.last_bytes
            .store(self.received.load(Ordering::Relaxed), Ordering::Relaxed);
        *self.last_at.lock() = Instant::now();
    }

    pub fn restore_meta(
        &self,
        filename: String,
        path: PathBuf,
        total: Option<u64>,
        received: u64,
        sha256: Option<String>,
        error: Option<String>,
        created_at_ms: i64,
        completed_at_ms: Option<i64>,
    ) {
        let part_dir = part_dir_for(&path);
        *self.filename.lock() = filename;
        *self.part_dir.lock() = part_dir;
        *self.save_path.lock() = path;
        self.set_total(total);
        self.received.store(received, Ordering::SeqCst);
        *self.sha256.lock() = sha256;
        *self.error.lock() = error;
        self.created_at_ms.store(created_at_ms, Ordering::Relaxed);
        *self.completed_at_ms.lock() = completed_at_ms;
        self.mark_dirty();
    }

    pub fn set_sources(&self, mirrors: &[String], total: Option<u64>) {
        let mut sources = vec![SourceState {
            url: self.spec.url.clone(),
            host: crate::util::domain_of(&self.spec.url),
            primary: true,
            healthy: true,
            failures: 0,
            bytes: 0,
            cooldown_until: None,
        }];
        for url in mirrors {
            sources.push(SourceState {
                url: url.clone(),
                host: crate::util::domain_of(url),
                primary: false,
                healthy: true,
                failures: 0,
                bytes: 0,
                cooldown_until: None,
            });
        }
        let _ = total;
        *self.sources.lock() = sources;
        self.source_cursor.store(0, Ordering::Relaxed);
    }

    pub fn pick_source(&self) -> (usize, String) {
        let mut sources = self.sources.lock();
        if sources.is_empty() {
            return (0, self.spec.url.clone());
        }
        let now = Instant::now();
        for source in sources.iter_mut() {
            if !source.healthy {
                if source
                    .cooldown_until
                    .map(|until| until <= now)
                    .unwrap_or(false)
                {
                    source.healthy = true;
                    source.failures = 0;
                    source.cooldown_until = None;
                }
            }
        }
        let start = self.source_cursor.fetch_add(1, Ordering::Relaxed) % sources.len();
        for offset in 0..sources.len() {
            let index = (start + offset) % sources.len();
            if sources[index].healthy {
                return (index, sources[index].url.clone());
            }
        }
        (0, sources[0].url.clone())
    }

    pub fn report_source_success(&self, index: usize) {
        if let Some(source) = self.sources.lock().get_mut(index) {
            source.failures = 0;
            source.healthy = true;
            source.cooldown_until = None;
        }
    }

    pub fn report_source_failure(&self, index: usize) {
        if let Some(source) = self.sources.lock().get_mut(index) {
            source.failures = source.failures.saturating_add(1);
            if source.failures >= 2 {
                source.healthy = false;
                source.cooldown_until = Some(Instant::now() + std::time::Duration::from_secs(60));
            }
        }
    }

    pub fn add_source_bytes(&self, index: usize, bytes: u64) {
        if let Some(source) = self.sources.lock().get_mut(index) {
            source.bytes = source.bytes.saturating_add(bytes);
        }
    }

    pub fn claim_lane(&self) -> u32 {
        let mut lanes = self.lanes.lock();
        if let Some(index) = lanes.iter().position(|lane| !lane.active) {
            lanes[index].active = true;
            return index as u32;
        }
        lanes.push(LaneState {
            total: 0,
            active: true,
        });
        (lanes.len() - 1) as u32
    }

    pub fn release_lane(&self, lane: u32) {
        if let Some(entry) = self.lanes.lock().get_mut(lane as usize) {
            entry.active = false;
        }
    }

    pub fn add_lane_bytes(&self, lane: u32, bytes: u64) {
        let mut lanes = self.lanes.lock();
        if let Some(entry) = lanes.get_mut(lane as usize) {
            entry.total = entry.total.saturating_add(bytes);
        } else {
            lanes.push(LaneState {
                total: bytes,
                active: true,
            });
        }
    }

    pub fn reset_lanes(&self) {
        self.lanes.lock().clear();
        self.peak_bps.store(0, Ordering::Relaxed);
        self.avg_bps.store(0, Ordering::Relaxed);
        self.active_ms.store(0, Ordering::Relaxed);
    }

    pub fn clear_active(&self) {
        let mut active = self.active.lock();
        for a in active.iter() {
            a.running.store(false, Ordering::Relaxed);
        }
        active.clear();
    }

    pub fn set_error(&self, message: impl Into<String>) {
        *self.error.lock() = Some(message.into());
        self.mark_dirty();
    }

    pub fn clear_error(&self) {
        *self.error.lock() = None;
    }
}
