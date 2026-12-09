use crate::dpapi;
use parking_lot::Mutex;
use sdm_engine::{DownloadSpec, RestoredTask, TaskSnapshot, TaskStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredTask {
    pub id: String,
    pub spec: DownloadSpec,
    pub status: TaskStatus,
    pub filename: String,
    pub save_path: String,
    pub total_bytes: Option<u64>,
    pub received_bytes: u64,
    pub sha256: Option<String>,
    pub error: Option<String>,
    pub created_at_ms: i64,
    pub completed_at_ms: Option<i64>,
    #[serde(default)]
    pub cookie_enc: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StoreFile {
    schema_version: u32,
    tasks: Vec<StoredTask>,
}

struct Inner {
    tasks: BTreeMap<String, StoredTask>,
    dirty: bool,
}

pub struct TaskStore {
    path: PathBuf,
    inner: Mutex<Inner>,
}

impl TaskStore {
    pub fn load(config_dir: &Path) -> Self {
        let path = config_dir.join("tasks.json");
        let mut tasks = BTreeMap::new();
        for candidate in [path.clone(), config_dir.join("tasks.json.bak")] {
            if let Ok(raw) = fs::read_to_string(&candidate) {
                if let Ok(file) = serde_json::from_str::<StoreFile>(&raw) {
                    for task in file.tasks {
                        tasks.insert(task.id.clone(), task);
                    }
                    break;
                }
            }
        }
        Self {
            path,
            inner: Mutex::new(Inner {
                tasks,
                dirty: false,
            }),
        }
    }

    pub fn insert(&self, id: &str, spec: &DownloadSpec) {
        let mut stored_spec = spec.clone();
        let cookie_enc = stored_spec.cookie.as_deref().and_then(dpapi::protect);
        stored_spec.cookie = None;
        let filename = stored_spec
            .filename
            .clone()
            .unwrap_or_else(|| "pending".to_string());
        let save_path = stored_spec
            .save_dir
            .join(&filename)
            .to_string_lossy()
            .to_string();
        let record = StoredTask {
            id: id.to_string(),
            spec: stored_spec,
            status: TaskStatus::Queued,
            filename,
            save_path,
            total_bytes: None,
            received_bytes: 0,
            sha256: None,
            error: None,
            created_at_ms: now_ms(),
            completed_at_ms: None,
            cookie_enc,
            category: None,
        };
        let mut inner = self.inner.lock();
        inner.tasks.insert(id.to_string(), record);
        inner.dirty = true;
    }

    pub fn apply(&self, snapshot: &TaskSnapshot) {
        let mut inner = self.inner.lock();
        let Some(record) = inner.tasks.get_mut(&snapshot.id) else {
            return;
        };
        record.status = snapshot.status;
        record.filename = snapshot.filename.clone();
        record.save_path = snapshot.save_path.clone();
        record.total_bytes = snapshot.total_bytes;
        record.received_bytes = snapshot.received_bytes;
        record.sha256 = snapshot.sha256.clone();
        record.error = snapshot.error.clone();
        record.completed_at_ms = snapshot.completed_at_ms;
        inner.dirty = true;
    }

    pub fn set_category(&self, id: &str, category: &str) {
        let mut inner = self.inner.lock();
        if let Some(record) = inner.tasks.get_mut(id) {
            record.category = Some(category.to_string());
            inner.dirty = true;
        }
    }

    /// 全部已归档任务的 id → 分类名。
    ///
    /// 引擎的 `TaskSnapshot` 是纯下载概念，不含分类；前端要显示徽标就得从这里补，
    /// 否则重启后只有新归档的任务有徽标，老任务全丢。
    pub fn categories(&self) -> std::collections::HashMap<String, String> {
        let inner = self.inner.lock();
        inner
            .tasks
            .iter()
            .filter_map(|(id, record)| {
                record
                    .category
                    .as_ref()
                    .map(|category| (id.clone(), category.clone()))
            })
            .collect()
    }

    pub fn remove(&self, id: &str) {
        let mut inner = self.inner.lock();
        inner.tasks.remove(id);
        inner.dirty = true;
    }

    pub fn save_if_dirty(&self) -> std::io::Result<()> {
        {
            let inner = self.inner.lock();
            if !inner.dirty {
                return Ok(());
            }
        }
        self.save()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let (tasks, _) = {
            let inner = self.inner.lock();
            let mut tasks: Vec<StoredTask> = inner.tasks.values().cloned().collect();
            for task in &mut tasks {
                task.spec.cookie = None;
            }
            (tasks, ())
        };
        let file = StoreFile {
            schema_version: 2,
            tasks,
        };
        let body = serde_json::to_string_pretty(&file)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut handle = fs::File::create(&tmp)?;
            handle.write_all(body.as_bytes())?;
            let _ = handle.sync_all();
        }
        let backup = self.path.with_extension("json.bak");
        if self.path.exists() {
            let _ = fs::copy(&self.path, &backup);
            let _ = fs::remove_file(&self.path);
        }
        fs::rename(&tmp, &self.path)?;
        self.inner.lock().dirty = false;
        Ok(())
    }

    /// Tasks to rehydrate plus the ids that were interrupted and are now paused.
    pub fn restore_plan(&self) -> (Vec<RestoredTask>, Vec<String>) {
        let inner = self.inner.lock();
        let mut items = Vec::new();
        let mut recovered = Vec::new();
        for record in inner.tasks.values() {
            if record.status == TaskStatus::Cancelled {
                continue;
            }
            let mut spec = record.spec.clone();
            if let Some(enc) = record.cookie_enc.as_deref() {
                spec.cookie = dpapi::unprotect(enc);
            }
            let status = match record.status {
                TaskStatus::Completed => TaskStatus::Completed,
                TaskStatus::Failed => TaskStatus::Failed,
                TaskStatus::Cancelled => continue,
                _ => {
                    recovered.push(record.id.clone());
                    TaskStatus::Paused
                }
            };
            let save_path = if record.save_path.trim().is_empty() {
                spec.save_dir.join(&record.filename)
            } else {
                PathBuf::from(&record.save_path)
            };
            items.push(RestoredTask {
                id: record.id.clone(),
                spec,
                status,
                filename: record.filename.clone(),
                save_path,
                total: record.total_bytes,
                received: record.received_bytes,
                sha256: record.sha256.clone(),
                error: record.error.clone(),
                created_at_ms: record.created_at_ms,
                completed_at_ms: record.completed_at_ms,
            });
        }
        (items, recovered)
    }

    pub fn spec_for(&self, id: &str) -> Option<DownloadSpec> {
        let inner = self.inner.lock();
        let record = inner.tasks.get(id)?;
        let mut spec = record.spec.clone();
        if let Some(enc) = record.cookie_enc.as_deref() {
            spec.cookie = dpapi::unprotect(enc);
        }
        Some(spec)
    }
}
