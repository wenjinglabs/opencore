//! Optional, per-install progress. Only active files need per-file storage.
//! Counters are sampled at UI cadence, never locked on the HTTP body path.
use super::{DownloadProgress, DownloadRequest, DownloadResult};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchStage {
    #[default]
    Checking,
    Game,
    Pack,
    Extracting,
    Runtime,
}

#[derive(Default, Debug, Clone)]
pub struct BatchSnapshot {
    pub stage: BatchStage,
    pub completed: usize,
    pub files: usize,
    pub ready_bytes: u64,
    pub total_bytes: Option<u64>,
    pub active: usize,
    pub current_file: String,
    pub file_bytes: u64,
    pub file_total: u64,
}

#[derive(Default)]
struct State {
    base: BatchSnapshot,
    active: Vec<(String, Arc<DownloadProgress>)>,
}

#[derive(Default)]
pub struct BatchTracker(Mutex<State>);

impl BatchTracker {
    pub(super) fn begin(&self, stage: BatchStage, requests: &[DownloadRequest]) {
        let total = requests
            .iter()
            .try_fold(0u64, |sum, r| sum.checked_add(r.expected_size?));
        let base = BatchSnapshot {
            stage,
            files: requests.len(),
            total_bytes: total.filter(|&n| n > 0),
            ..Default::default()
        };
        *self.0.lock().unwrap() = State {
            base,
            active: Vec::new(),
        };
    }

    pub(super) fn open(&self, request: &DownloadRequest) -> Arc<DownloadProgress> {
        let progress = Arc::new(DownloadProgress::default());
        let name = request
            .destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .filter(|c| !c.is_control())
            .take(180)
            .collect();
        self.0.lock().unwrap().active.push((name, progress.clone()));
        progress
    }

    pub(super) fn close(&self, progress: &Arc<DownloadProgress>, done: Option<&DownloadResult>) {
        let mut state = self.0.lock().unwrap();
        state.active.retain(|(_, p)| !Arc::ptr_eq(p, progress));
        if let Some(done) = done {
            state.base.completed += 1;
            state.base.ready_bytes = state.base.ready_bytes.saturating_add(done.bytes);
        }
    }

    /// Logical stage progress includes resumed prefixes, never failed attempts.
    pub fn snapshot(&self) -> BatchSnapshot {
        let state = self.0.lock().unwrap();
        let mut result = state.base.clone();
        result.active = state.active.len();
        for (name, progress) in &state.active {
            let (bytes, total, _) = progress.snapshot();
            result.ready_bytes = result.ready_bytes.saturating_add(bytes);
            // Prefer a large active file over rapidly changing tiny assets.
            if result.current_file.is_empty() || total > result.file_total {
                result.current_file.clone_from(name);
                result.file_bytes = bytes;
                result.file_total = total;
            }
        }
        result
    }
}
