//! Multi-source async downloader with HTTP Range resume, streaming hashing and
//! atomic read-only commit.

use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{ACCEPT_ENCODING, RANGE};
use reqwest::StatusCode;
use sha1::{Digest as _, Sha1};
use sha2::{Sha256, Sha512};
use tokio::io::{AsyncWriteExt, BufWriter};

mod adaptive;
mod batch;
mod mirrors;
pub use batch::{BatchSnapshot, BatchStage, BatchTracker};
mod ranges;
mod selection;
mod validator;

use tokio::sync::Semaphore;

const DEFAULT_MAX_CONCURRENCY: usize = 8;
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const PART_SUFFIX: &str = ".part";
const COALESCE_BYTES: usize = 32 * 1024;

/// Tunables for [`Downloader`].
#[derive(Debug, Clone)]
pub struct DownloaderConfig {
    /// Shared concurrency budget for file requests and their parallel ranges.
    pub max_concurrency: usize,
    pub connect_timeout: Duration,
    pub user_agent: String,
}

impl Default for DownloaderConfig {
    fn default() -> Self {
        Self {
            max_concurrency: DEFAULT_MAX_CONCURRENCY,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            user_agent: format!("opencore/{}", env!("CARGO_PKG_VERSION")),
        }
    }
}

/// Why a single download source failed (mirrors are tried in order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceFailureKind {
    Http { status: u16 },
    ChecksumMismatch { expected: String, actual: String },
    SizeMismatch { expected: u64, actual: u64 },
    Protocol(String),
    Transport(String),
    LocalIo(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFailure {
    pub url: String,
    pub kind: SourceFailureKind,
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("no download sources configured")]
    NoSources,
    #[error("failed to build HTTP client: {0}")]
    Client(String),
    #[error("local IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("all download sources failed: {failures:?}")]
    AllSourcesFailed { failures: Vec<SourceFailure> },
}

/// One file to download. Sources are tried in order; earlier entries win.
#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub sources: Vec<String>,
    pub destination: PathBuf,
    /// Expected lowercase hex SHA-1, verified while streaming.
    pub expected_sha1: Option<String>,
    /// Expected lowercase hex SHA-256, verified while streaming.
    pub expected_sha256: Option<String>,
    /// Expected lowercase hex SHA-512, verified while streaming.
    pub expected_sha512: Option<String>,
    /// Expected final file size in bytes.
    pub expected_size: Option<u64>,
}

impl DownloadRequest {
    pub fn new(
        destination: impl Into<PathBuf>,
        sources: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            sources: sources.into_iter().map(Into::into).collect(),
            destination: destination.into(),
            expected_sha1: None,
            expected_sha256: None,
            expected_sha512: None,
            expected_size: None,
        }
    }

    pub fn with_sha1(mut self, sha1: impl Into<String>) -> Self {
        self.expected_sha1 = Some(sha1.into());
        self
    }

    pub fn with_sha256(mut self, sha256: impl Into<String>) -> Self {
        self.expected_sha256 = Some(sha256.into());
        self
    }

    pub fn with_sha512(mut self, sha512: impl Into<String>) -> Self {
        self.expected_sha512 = Some(sha512.into());
        self
    }

    pub fn with_expected_size(mut self, size: u64) -> Self {
        self.expected_size = Some(size);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadResult {
    pub path: PathBuf,
    pub bytes: u64,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    pub sha512: Option<String>,
    pub source: String,
    /// Bytes that were already present in the `.part` file before this attempt.
    pub resumed_from: u64,
}

type Completion = (
    usize,
    DownloadRequest,
    Result<DownloadResult, DownloadError>,
);

/// Snapshot of one transfer, including any verified or resumable prefix.
#[derive(Default)]
pub struct DownloadProgress {
    done: AtomicU64,
    total: AtomicU64,
    lanes: std::sync::atomic::AtomicUsize,
}

impl DownloadProgress {
    /// (contiguous bytes written, total if known, transfer parallelism).
    pub fn snapshot(&self) -> (u64, u64, usize) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
            self.lanes.load(Ordering::Relaxed).max(1),
        )
    }
}

struct Transfer<'a> {
    validator: Option<&'a validator::Validator>,
    counter: Option<&'a AtomicU64>,
    progress: Option<&'a DownloadProgress>,
    limit: u64,
    probe_unknown: bool,
}

impl Transfer<'_> {
    fn prior(&self, offset: u64) -> Option<&(u64, reqwest::header::HeaderValue)> {
        self.validator?.prior.as_ref().filter(|_| offset > 0)
    }

    fn start(
        &self,
        offset: u64,
        total: Option<u64>,
        lanes: usize,
    ) -> Result<(), SourceFailureKind> {
        if offset > self.limit || total.is_some_and(|size| size > self.limit) {
            return Err(too_large());
        }
        if let Some(progress) = self.progress {
            progress.done.store(offset, Ordering::Relaxed);
            progress.total.store(total.unwrap_or(0), Ordering::Relaxed);
        }
        self.lanes(lanes);
        Ok(())
    }

    fn lanes(&self, n: usize) {
        if let Some(progress) = self.progress {
            progress.lanes.store(n, Ordering::Relaxed);
        }
    }

    fn written(&self, bytes: u64) {
        if let Some(counter) = self.counter {
            counter.fetch_add(bytes, Ordering::Relaxed);
        }
        if let Some(progress) = self.progress {
            progress.done.fetch_add(bytes, Ordering::Relaxed);
        }
    }
}

fn too_large() -> SourceFailureKind {
    SourceFailureKind::Protocol("file exceeds download limit".into())
}

/// Async downloader sharing one HTTP/2 connection-pooled client.
#[derive(Clone)]
pub struct Downloader {
    mirrors: Arc<mirrors::Mirrors>,
    tracker: Option<Arc<BatchTracker>>,
    client: reqwest::Client,
    config: DownloaderConfig,
    counter: Option<Arc<AtomicU64>>,
    slots: Arc<Semaphore>,
    direct: bool,
}

impl Downloader {
    pub fn new(config: DownloaderConfig) -> Result<Self, DownloadError> {
        Self::build(config, false)
    }

    /// For allowlisted URLs supplied by the host. Never follows redirects,
    /// and keeps host-owned files writable after atomic publication.
    pub fn for_resources(&self) -> Result<Self, DownloadError> {
        let mut strict = Self::build(self.config.clone(), true)?;
        strict.slots = self.slots.clone();
        strict.mirrors = self.mirrors.clone();
        Ok(strict)
    }

    /// Replace host-selected HTTPS prefix pairs on this client and its clones.
    /// One origin and mirror separated by a tab per line. Empty clears them.
    pub fn configure_mirrors(&self, rules: &str) -> Result<(), &'static str> {
        self.mirrors.replace(rules)
    }

    fn build(config: DownloaderConfig, direct: bool) -> Result<Self, DownloadError> {
        let mut builder = reqwest::Client::builder()
            .user_agent(config.user_agent.clone())
            .connect_timeout(config.connect_timeout)
            .read_timeout(Duration::from_secs(60));
        if direct {
            builder = builder.redirect(reqwest::redirect::Policy::none());
        }
        let client = builder
            .build()
            .map_err(|err| DownloadError::Client(err.to_string()))?;
        Ok(Self {
            mirrors: Arc::default(),
            tracker: None,
            client,
            slots: Arc::new(Semaphore::new(
                config.max_concurrency.clamp(1, Semaphore::MAX_PERMITS),
            )),
            direct,
            config,
            counter: None,
        })
    }

    /// Count new response bytes across this download batch, excluding cached prefixes.
    pub fn with_byte_counter(mut self, counter: Arc<AtomicU64>) -> Self {
        self.counter = Some(counter);
        self
    }

    /// Attach a fresh tracker for one install with sequential download stages.
    pub fn with_batch_tracker(mut self, tracker: Arc<BatchTracker>) -> Self {
        self.tracker = Some(tracker);
        self
    }

    pub fn set_stage(&self, stage: BatchStage) {
        if let Some(tracker) = &self.tracker {
            tracker.begin(stage, &[]);
        }
    }

    pub fn with_default_config() -> Result<Self, DownloadError> {
        Self::new(DownloaderConfig::default())
    }

    /// Size the shared HTTP budget once per client, retaining conservative
    /// defaults if the OS does not expose its processor or memory limits.
    pub fn for_device() -> Result<Self, DownloadError> {
        let cpus = std::thread::available_parallelism().map_or(1, usize::from);
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        Self::new(DownloaderConfig {
            max_concurrency: adaptive::device_slots(cpus, &meminfo),
            ..Default::default()
        })
    }

    /// Maximum concurrent logical HTTP requests, including file slices.
    pub fn request_budget(&self) -> usize {
        self.config.max_concurrency.clamp(1, Semaphore::MAX_PERMITS)
    }

    /// Downloads one file, falling back through `request.sources` in order.
    pub async fn download(
        &self,
        request: DownloadRequest,
    ) -> Result<DownloadResult, DownloadError> {
        self.download_inner(&request, u64::MAX, None, true).await
    }

    /// Limit the response even when its size is not announced. Use one
    /// progress object per call and a unique destination per active job.
    pub async fn download_limited(
        &self,
        request: DownloadRequest,
        limit: u64,
        progress: &DownloadProgress,
    ) -> Result<DownloadResult, DownloadError> {
        self.download_inner(&request, limit, Some(progress), true)
            .await
    }

    async fn download_inner(
        &self,
        request: &DownloadRequest,
        limit: u64,
        progress: Option<&DownloadProgress>,
        probe_unknown: bool,
    ) -> Result<DownloadResult, DownloadError> {
        if request.sources.is_empty() {
            return Err(DownloadError::NoSources);
        }
        if let Some(parent) = request.destination.parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent).await?;
            }
        }
        let _slot = self
            .slots
            .acquire()
            .await
            .expect("private download semaphore");
        let part = part_path(&request.destination);
        let transfer = Transfer {
            validator: None,
            counter: self.counter.as_deref(),
            progress,
            limit,
            probe_unknown,
        };
        let mut failures = Vec::new();
        for origin in &request.sources {
            let mirror = self.mirrors.candidate(request, origin, self.direct);
            let selector = mirror.as_ref().and_then(|m| m.selector.as_ref());
            let mut sources = [Some(origin), mirror.as_ref().map(|m| &m.url)];
            if let Some(alt) = sources[1] {
                let prefer_mirror = match selector {
                    None => true,
                    Some(s) => {
                        s.prefer_mirror(
                            self,
                            [origin, alt],
                            request.expected_size.unwrap_or(0),
                            &part,
                        )
                        .await
                    }
                };
                if prefer_mirror {
                    sources.swap(0, 1);
                }
            }
            for url in sources.into_iter().flatten() {
                let started = std::time::Instant::now();
                let result = download_from_source(self, url, request, &part, &transfer).await;
                if let Some(s) = selector {
                    s.record(url != origin, started.elapsed(), &result);
                }
                match result {
                    Ok(result) => return Ok(result),
                    Err(kind) => failures.push(SourceFailure {
                        url: url.clone(),
                        kind,
                    }),
                }
            }
        }
        Err(DownloadError::AllSourcesFailed { failures })
    }

    /// Fetches a small text document (e.g. JSON manifests) through the shared client.
    pub async fn fetch_text(&self, url: &str) -> Result<String, DownloadError> {
        let _slot = self
            .slots
            .acquire()
            .await
            .expect("private download semaphore");
        let failure = |kind: SourceFailureKind| DownloadError::AllSourcesFailed {
            failures: vec![SourceFailure {
                url: url.to_string(),
                kind,
            }],
        };
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|err| failure(SourceFailureKind::Transport(err.to_string())))?;
        let status = response.status();
        if !status.is_success() {
            return Err(failure(SourceFailureKind::Http {
                status: status.as_u16(),
            }));
        }
        response
            .text()
            .await
            .map_err(|err| failure(SourceFailureKind::Transport(err.to_string())))
    }

    /// Yield a completion as soon as a slot is free, even if an earlier
    /// request is still running. Dropping this stream cancels in-flight work.
    fn completions(
        &self,
        requests: Vec<DownloadRequest>,
        tracked: bool,
    ) -> impl futures_util::Stream<Item = Completion> + '_ {
        // Avoid speculative range requests for batches of unsized metadata.
        let single = requests.len() == 1;
        let window = adaptive::Batch::new(requests.len(), self.config.max_concurrency);
        let pending = requests.into_iter().enumerate();
        let active = futures_util::stream::FuturesUnordered::new();
        // Lowering the target never cancels a healthy transfer. A completion
        // replenishes the queue only once it fits the current window.
        Box::pin(futures_util::stream::unfold(
            (window, pending, active),
            move |(mut window, mut pending, mut active)| async move {
                while active.len() < window.width() {
                    let Some((index, request)) = pending.next() else {
                        break;
                    };
                    active.push(async move {
                        let tracker = self.tracker.as_ref().filter(|_| tracked);
                        let progress = tracker.map(|t| t.open(&request));
                        let result = self
                            .download_inner(&request, u64::MAX, progress.as_deref(), single)
                            .await;
                        if let (Some(t), Some(p)) = (tracker, progress) {
                            t.close(&p, result.as_ref().ok());
                        }
                        (index, request, result)
                    });
                }
                let done = active.next().await?;
                window.complete(&done.2, pending.len());
                Some((done, (window, pending, active)))
            },
        ))
    }

    /// Downloads multiple files concurrently (bounded by `max_concurrency`),
    /// returning results in the same order as `requests`.
    pub async fn download_many(
        &self,
        requests: Vec<DownloadRequest>,
    ) -> Vec<Result<DownloadResult, DownloadError>> {
        let mut results: Vec<_> = (0..requests.len()).map(|_| None).collect();
        let mut jobs = self.completions(requests, false);
        while let Some((index, _, result)) = jobs.next().await {
            results[index] = Some(result);
        }
        results
            .into_iter()
            .map(|item| item.expect("one result per request"))
            .collect()
    }

    /// Total verified file bytes, including any resumed prefixes. Retain only
    /// transport failures for retry, never a second copy of the entire batch.
    /// Finish the current pass before returning the first permanent error in
    /// input order. Mirror failures of any other kind are not retried.
    pub async fn download_batch(
        &self,
        requests: Vec<DownloadRequest>,
        transport_retries: u8,
    ) -> Result<u64, DownloadError> {
        self.download_stage(BatchStage::Game, requests, transport_retries)
            .await
    }

    pub async fn download_stage(
        &self,
        stage: BatchStage,
        mut requests: Vec<DownloadRequest>,
        mut transport_retries: u8,
    ) -> Result<u64, DownloadError> {
        if let Some(tracker) = &self.tracker {
            tracker.begin(stage, &requests);
        }
        let mut bytes = 0;
        loop {
            let mut jobs = self.completions(requests, true);
            let mut retry = Vec::new();
            let mut failed: Option<(usize, DownloadError)> = None;
            while let Some((index, request, result)) = jobs.next().await {
                match result {
                    Ok(done) => bytes += done.bytes,
                    Err(DownloadError::AllSourcesFailed { failures })
                        if transport_retries > 0
                            && failures
                                .iter()
                                .all(|f| matches!(f.kind, SourceFailureKind::Transport(_))) =>
                    {
                        retry.push((index, request));
                    }
                    Err(error) if failed.as_ref().is_none_or(|(first, _)| index < *first) => {
                        failed = Some((index, error));
                    }
                    Err(_) => {}
                }
            }
            if let Some((_, error)) = failed {
                return Err(error);
            }
            if retry.is_empty() {
                return Ok(bytes);
            }
            retry.sort_unstable_by_key(|(index, _)| *index);
            requests = retry.into_iter().map(|(_, request)| request).collect();
            transport_retries -= 1;
        }
    }
}

async fn download_from_source(
    downloader: &Downloader,
    url: &str,
    request: &DownloadRequest,
    part: &Path,
    transfer: &Transfer<'_>,
) -> Result<DownloadResult, SourceFailureKind> {
    transfer.start(0, request.expected_size, 1)?;
    let has_digest = request.expected_sha1.is_some()
        || request.expected_sha256.is_some()
        || request.expected_sha512.is_some();
    let mut prefix = tokio::fs::metadata(part)
        .await
        .ok()
        .filter(|m| m.is_file())
        .map_or(0, |m| m.len());
    let mut validator = None;
    if downloader.direct && !has_digest {
        let entity = validator::Validator::load(part, url, prefix).await;
        if entity.prior.is_none() {
            prefix = 0;
        }
        validator = Some(entity);
    } else if downloader.direct && prefix > 0 {
        // The caller may have switched from an unverified to a pinned resource.
        remove_file_if_exists(&part.with_extension("part.etag"))
            .await
            .map_err(io_failure)?;
    }
    let session = Transfer {
        validator: validator.as_ref(),
        ..*transfer
    };
    let transfer = &session;

    // At most one fresh, non-ranged GET after a stale prefix or server
    // inconsistency. A 200 response to the first probe is already that GET.
    'attempt: for attempt in 0..2 {
        let offset = if attempt == 0
            && prefix <= transfer.limit
            && request.expected_size.is_none_or(|n| prefix <= n)
        {
            prefix
        } else {
            0
        };
        let mut hasher = StreamingHasher::new(
            request.expected_sha1.is_some(),
            request.expected_sha256.is_some(),
            request.expected_sha512.is_some(),
        );
        let plan = if offset > 0 && has_digest && request.expected_size == Some(offset) {
            // An interruption between the final write and rename need not
            // force a redownload. Verify the entire part before publishing.
            hash_existing_part(part, offset, &mut hasher).await?;
            transfer.start(offset, Some(offset), 1)?;
            ranges::Outcome::Finished(offset)
        } else if attempt == 0 {
            ranges::try_parallel(
                downloader,
                url,
                request,
                part,
                offset,
                &mut hasher,
                transfer,
            )
            .await?
        } else {
            ranges::Outcome::Single(None)
        };
        let (resumed_from, total) = match plan {
            ranges::Outcome::Restart => continue,
            ranges::Outcome::Finished(size) => (offset, size),
            ranges::Outcome::Single(response) => {
                let from_probe = response.is_some();
                let response = match response {
                    Some(response) => response,
                    None => {
                        let mut builder = downloader
                            .client
                            .get(url)
                            .header(ACCEPT_ENCODING, "identity");
                        if offset > 0 {
                            builder = builder.header(RANGE, format!("bytes={offset}-"));
                            if let Some((_, tag)) = transfer.prior(offset) {
                                builder = builder.header(reqwest::header::IF_RANGE, tag);
                            }
                        }
                        builder.send().await.map_err(transport)?
                    }
                };
                let (start, announced) = match response.status() {
                    StatusCode::PARTIAL_CONTENT if offset > 0 || from_probe => {
                        let Some(total) =
                            ranges::validate(&response, offset, u64::MAX, request.expected_size)
                        else {
                            continue;
                        };
                        if transfer.prior(offset).is_some_and(|(size, tag)| {
                            total != *size || ranges::strong_etag(&response).as_ref() != Some(tag)
                        }) {
                            continue;
                        }
                        (offset, Some(total))
                    }
                    StatusCode::RANGE_NOT_SATISFIABLE if offset > 0 => {
                        remove_file_if_exists(part).await.map_err(io_failure)?;
                        continue;
                    }
                    StatusCode::OK => (0, response.content_length()),
                    status => {
                        return Err(SourceFailureKind::Http {
                            status: status.as_u16(),
                        })
                    }
                };
                transfer.start(start, announced.or(request.expected_size), 1)?;
                let written =
                    write_body(response, part, start, announced, &mut hasher, transfer).await?;
                let total = start + written;
                if let Some(expected) = announced.filter(|size| *size != total) {
                    let _ = tokio::fs::remove_file(part).await;
                    return Err(SourceFailureKind::SizeMismatch {
                        expected,
                        actual: total,
                    });
                }
                (start, total)
            }
        };
        if downloader.direct && total == 0 {
            let _ = tokio::fs::remove_file(part).await;
            return Err(SourceFailureKind::Protocol("empty resource".into()));
        }
        if let Some(expected) = request.expected_size {
            if total != expected {
                let _ = tokio::fs::remove_file(part).await;
                return Err(SourceFailureKind::SizeMismatch {
                    expected,
                    actual: total,
                });
            }
        }

        let (actual_sha1, actual_sha256, actual_sha512) = hasher.finish_hex();
        for (expected, actual) in [
            (request.expected_sha1.as_deref(), actual_sha1.as_deref()),
            (request.expected_sha256.as_deref(), actual_sha256.as_deref()),
            (request.expected_sha512.as_deref(), actual_sha512.as_deref()),
        ] {
            if let Some(expected) = expected {
                let actual = actual.unwrap_or_default();
                if !actual.eq_ignore_ascii_case(expected) {
                    let _ = tokio::fs::remove_file(part).await;
                    if resumed_from > 0 {
                        // A damaged cached prefix cannot be repaired by
                        // downloading its suffix again. Retry once from zero.
                        continue 'attempt;
                    }
                    return Err(SourceFailureKind::ChecksumMismatch {
                        expected: expected.to_string(),
                        actual: actual.to_string(),
                    });
                }
            }
        }

        if resumed_from == total && total > 0 {
            tokio::fs::OpenOptions::new()
                .write(true)
                .open(part)
                .await
                .map_err(io_failure)?
                .sync_all()
                .await
                .map_err(io_failure)?;
        }

        // No await between making the part read-only and committing it: dropping
        // the install future must not strand a read-only, unresumable part.
        #[cfg(windows)]
        if request.destination.is_file() {
            clear_readonly(&request.destination).map_err(io_failure)?;
        }
        if !downloader.direct {
            set_readonly_0444(part).map_err(io_failure)?;
        }
        if let Err(err) = std::fs::rename(part, &request.destination) {
            let _ = clear_readonly(part);
            return Err(io_failure(err));
        }

        if let Some(entity) = validator {
            entity.clear();
        }
        return Ok(DownloadResult {
            path: request.destination.clone(),
            bytes: total,
            sha1: requested_hash(request.expected_sha1.as_ref(), actual_sha1),
            sha256: requested_hash(request.expected_sha256.as_ref(), actual_sha256),
            sha512: requested_hash(request.expected_sha512.as_ref(), actual_sha512),
            source: url.to_string(),
            resumed_from,
        });
    }

    Err(SourceFailureKind::Protocol(
        "range not satisfiable after restart".to_string(),
    ))
}

fn transport(err: reqwest::Error) -> SourceFailureKind {
    SourceFailureKind::Transport(err.without_url().to_string())
}

// HTTP/2 may signal END_STREAM in a final empty DATA frame.
async fn check_tail<B: AsRef<[u8]>>(
    stream: &mut (impl futures_util::Stream<Item = Result<B, reqwest::Error>> + Unpin),
) -> Result<(), SourceFailureKind> {
    while let Some(frame) = stream.next().await {
        if !frame.map_err(transport)?.as_ref().is_empty() {
            return Err(SourceFailureKind::Protocol(
                "bytes after content length".into(),
            ));
        }
    }
    Ok(())
}

async fn write_body(
    response: reqwest::Response,
    part: &Path,
    resumed_from: u64,
    announced: Option<u64>,
    hasher: &mut StreamingHasher,
    transfer: &Transfer<'_>,
) -> Result<u64, SourceFailureKind> {
    let length = response.content_length();
    let tag = transfer
        .validator
        .and_then(|_| ranges::strong_etag(&response));
    let mut stream = response.bytes_stream();
    // Many assets arrive in one HTTP frame. Keep that frame, and perform the
    // open, write and durable sync in one blocking job. Partial frames still
    // go through the resumable streaming writer below.
    let first =
        if transfer.validator.is_none() && resumed_from == 0 && matches!(length, Some(1..=16384)) {
            match stream.next().await {
                Some(Ok(data)) if Some(data.len() as u64) == length => {
                    check_tail(&mut stream).await?;
                    let bytes = data.len() as u64;
                    hasher.update(&data);
                    let path = part.to_owned();
                    tokio::task::spawn_blocking(move || {
                        use std::io::Write;
                        let mut file = std::fs::File::create(path)?;
                        file.write_all(&data)?;
                        file.sync_all()
                    })
                    .await
                    .map_err(|e| SourceFailureKind::LocalIo(e.to_string()))?
                    .map_err(io_failure)?;
                    transfer.written(bytes);
                    return Ok(bytes);
                }
                first => first,
            }
        } else {
            None
        };
    let file = if resumed_from > 0 {
        let file = tokio::fs::OpenOptions::new()
            .append(true)
            .open(part)
            .await
            .map_err(io_failure)?;
        hash_existing_part(part, resumed_from, hasher).await?;
        file
    } else {
        tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(part)
            .await
            .map_err(io_failure)?
    };

    if let (0, Some(entity)) = (resumed_from, transfer.validator) {
        entity.begin(announced, tag.as_ref()).await?;
    }
    // Coalesce fragmented, unknown-length HTTP bodies before dispatching
    // blocking file writes. Fixed-length bodies retain the direct fast path.
    let capacity = if length.is_none() { COALESCE_BYTES } else { 0 };
    let mut output = BufWriter::with_capacity(capacity, file);
    let mut downloaded = 0u64;
    let mut stream = futures_util::stream::iter(first).chain(stream);
    while let Some(chunk) = stream.next().await {
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(error) => {
                // A mirror or retry must see the full resumable prefix.
                output.flush().await.map_err(io_failure)?;
                return Err(SourceFailureKind::Transport(error.to_string()));
            }
        };
        if chunk.len() as u64 > transfer.limit - resumed_from - downloaded {
            output.flush().await.map_err(io_failure)?;
            return Err(too_large());
        }
        output.write_all(&chunk).await.map_err(io_failure)?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        transfer.written(chunk.len() as u64);
    }
    output.flush().await.map_err(io_failure)?;
    let file = output.into_inner();
    file.sync_all().await.map_err(io_failure)?;
    drop(file);
    Ok(downloaded)
}

fn requested_hash(expected: Option<&String>, actual: Option<String>) -> Option<String> {
    expected.map(|_| actual.unwrap_or_default())
}

#[derive(Default)]
struct StreamingHasher {
    sha1: Option<Sha1>,
    sha256: Option<Sha256>,
    sha512: Option<Sha512>,
}

impl StreamingHasher {
    fn new(sha1: bool, sha256: bool, sha512: bool) -> Self {
        Self {
            sha1: sha1.then(Sha1::new),
            sha256: sha256.then(Sha256::new),
            sha512: sha512.then(Sha512::new),
        }
    }

    fn update(&mut self, data: &[u8]) {
        if let Some(hasher) = &mut self.sha1 {
            hasher.update(data);
        }
        if let Some(hasher) = &mut self.sha256 {
            hasher.update(data);
        }
        if let Some(hasher) = &mut self.sha512 {
            hasher.update(data);
        }
    }

    fn finish_hex(self) -> (Option<String>, Option<String>, Option<String>) {
        (
            self.sha1.map(|hasher| hex_lower(&hasher.finalize())),
            self.sha256.map(|hasher| hex_lower(&hasher.finalize())),
            self.sha512.map(|hasher| hex_lower(&hasher.finalize())),
        )
    }
}

async fn hash_existing_part(
    part: &Path,
    existing_len: u64,
    hasher: &mut StreamingHasher,
) -> Result<(), SourceFailureKind> {
    use tokio::io::AsyncReadExt;

    let mut file = tokio::fs::File::open(part).await.map_err(io_failure)?;
    let mut remaining = existing_len;
    let mut buffer = vec![0u8; 64 * 1024];
    while remaining > 0 {
        let to_read = remaining.min(buffer.len() as u64) as usize;
        let read = file
            .read(&mut buffer[..to_read])
            .await
            .map_err(io_failure)?;
        if read == 0 {
            return Err(SourceFailureKind::LocalIo(format!(
                "partial file is shorter than expected ({existing_len} bytes)"
            )));
        }
        hasher.update(&buffer[..read]);
        remaining -= read as u64;
    }
    Ok(())
}

fn part_path(destination: &Path) -> PathBuf {
    let mut name = destination.as_os_str().to_os_string();
    name.push(PART_SUFFIX);
    PathBuf::from(name)
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn io_failure(err: std::io::Error) -> SourceFailureKind {
    SourceFailureKind::LocalIo(err.to_string())
}

async fn remove_file_if_exists(path: &Path) -> std::io::Result<()> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

pub async fn remove_file_force(path: &Path) -> std::io::Result<()> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            clear_readonly(path)?;
            match tokio::fs::remove_file(path).await {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(err) => Err(err),
            }
        }
        Err(err) => Err(err),
    }
}

#[cfg(unix)]
pub fn set_readonly_0444(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o444))
}

#[cfg(not(unix))]
pub fn set_readonly_0444(path: &Path) -> std::io::Result<()> {
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(path, permissions)
}

#[cfg(unix)]
fn clear_readonly(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644))
}

#[cfg(not(unix))]
#[allow(clippy::permissions_set_readonly_false)] // Windows: clear the read-only attribute only
fn clear_readonly(path: &Path) -> std::io::Result<()> {
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(path, permissions)
}

#[cfg(test)]
mod tests {
    mod parallel;
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::net::SocketAddr;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::task::JoinHandle;

    #[tokio::test]
    async fn empty_end_stream_is_legal_but_trailing_payload_is_not() {
        let mut empty = futures_util::stream::iter([Ok(b"")]);
        assert!(check_tail(&mut empty).await.is_ok());
        let mut extra = futures_util::stream::iter([Ok(&b""[..]), Ok(&b"x"[..])]);
        assert!(matches!(
            check_tail(&mut extra).await,
            Err(SourceFailureKind::Protocol(_))
        ));
    }

    #[derive(Clone, Default)]
    struct MockRoute {
        tag: Option<&'static str>,
        body: Arc<Vec<u8>>,
        bounded: parallel::Behavior,
        status: Option<u16>,
        ignore_range: bool,
        delay_ms: u64,
        gate: Option<Arc<tokio::sync::Notify>>,
        drop_once_after: Option<usize>,
        chunked: bool,
    }

    impl MockRoute {
        fn ok(body: impl Into<Vec<u8>>) -> Self {
            Self {
                body: Arc::new(body.into()),
                ..Self::default()
            }
        }

        fn status(status: u16) -> Self {
            Self {
                status: Some(status),
                ..Self::default()
            }
        }

        fn ignoring_range(mut self) -> Self {
            self.ignore_range = true;
            self
        }

        fn delayed(mut self, delay_ms: u64) -> Self {
            self.delay_ms = delay_ms;
            self
        }

        fn drop_first_after(mut self, bytes: usize) -> Self {
            self.drop_once_after = Some(bytes);
            self
        }
    }

    #[derive(Default)]
    struct MockShared {
        routes: Mutex<HashMap<String, MockRoute>>,
        dropped_once: Mutex<HashSet<String>>,
        range_headers: Mutex<Vec<String>>,
        conditional: AtomicUsize,
        request_paths: Mutex<Vec<String>>,
        active: AtomicUsize,
        max_active: AtomicUsize,
    }

    struct MockServer {
        addr: SocketAddr,
        shared: Arc<MockShared>,
        task: JoinHandle<()>,
    }

    impl MockServer {
        async fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let shared = Arc::new(MockShared::default());
            let server_shared = Arc::clone(&shared);
            let task = tokio::spawn(async move {
                while let Ok((mut socket, _)) = listener.accept().await {
                    let shared = Arc::clone(&server_shared);
                    tokio::spawn(async move {
                        handle_connection(&mut socket, &shared).await;
                    });
                }
            });
            Self { addr, shared, task }
        }

        fn url(&self, path: &str) -> String {
            format!("http://{}{path}", self.addr)
        }

        fn route(&self, path: &str, route: MockRoute) {
            self.shared
                .routes
                .lock()
                .unwrap()
                .insert(path.to_string(), route);
        }

        fn range_headers(&self) -> Vec<String> {
            self.shared.range_headers.lock().unwrap().clone()
        }

        fn max_active(&self) -> usize {
            self.shared.max_active.load(Ordering::SeqCst)
        }
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            self.task.abort();
        }
    }

    async fn handle_connection(socket: &mut TcpStream, shared: &MockShared) {
        let mut buf = Vec::new();
        let mut tmp = [0u8; 1024];
        while !buf.windows(4).any(|window| window == b"\r\n\r\n") {
            match socket.read(&mut tmp).await {
                Ok(0) | Err(_) => return,
                Ok(n) => {
                    buf.extend_from_slice(&tmp[..n]);
                    if buf.len() > 64 * 1024 {
                        return;
                    }
                }
            }
        }

        let text = String::from_utf8_lossy(&buf);
        let mut lines = text.split("\r\n");
        let Some(request_line) = lines.next() else {
            return;
        };
        let mut parts = request_line.split_whitespace();
        let _method = parts.next();
        let Some(path) = parts.next() else {
            return;
        };
        let path = path.to_string();
        let mut headers = HashMap::new();
        for line in lines {
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
            }
        }

        shared.request_paths.lock().unwrap().push(path.clone());
        let route = shared.routes.lock().unwrap().get(&path).cloned();
        let current = shared.active.fetch_add(1, Ordering::SeqCst) + 1;
        shared.max_active.fetch_max(current, Ordering::SeqCst);
        let _ = write_response(socket, shared, &path, &headers, route).await;
        shared.active.fetch_sub(1, Ordering::SeqCst);
    }

    async fn write_response(
        socket: &mut TcpStream,
        shared: &MockShared,
        path: &str,
        headers: &HashMap<String, String>,
        route: Option<MockRoute>,
    ) -> std::io::Result<()> {
        let Some(route) = route else {
            return write_status_only(socket, 404).await;
        };
        if let Some(status) = route.status {
            return write_status_only(socket, status).await;
        }
        if let Some(gate) = &route.gate {
            gate.notified().await;
        }
        if route.delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(route.delay_ms)).await;
        }
        if let Some(range) = headers.get("range") {
            shared.range_headers.lock().unwrap().push(range.clone());
            if !route.ignore_range && !range.ends_with('-') {
                return parallel::respond(socket, shared, headers, &route, range).await;
            }
        }
        let tag = route
            .tag
            .map(|v| format!("ETag: {v}\r\n"))
            .unwrap_or_default();
        if headers.get("if-range").is_some_and(|v| v == "\"one\"") {
            shared.conditional.fetch_add(1, Ordering::SeqCst);
        }
        if let Some(after) = route.drop_once_after {
            let first = shared.dropped_once.lock().unwrap().insert(path.to_string());
            if first {
                let body = &route.body[..after.min(route.body.len())];
                let framing = if route.chunked {
                    format!(
                        "Transfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n",
                        body.len()
                    )
                } else {
                    format!(
                        "Content-Length: {}\r\nConnection: close\r\n\r\n",
                        route.body.len()
                    )
                };
                socket
                    .write_all(format!("HTTP/1.1 200 OK\r\n{tag}{framing}").as_bytes())
                    .await?;
                socket.write_all(body).await?;
                if route.chunked {
                    // Close before the required terminal zero-length chunk.
                    socket.write_all(b"\r\n").await?;
                }
                socket.flush().await?;
                return Ok(());
            }
        }

        let range_start = if route.ignore_range {
            None
        } else {
            headers
                .get("range")
                .and_then(|value| parse_range_start(value))
        };
        if let Some(start) = range_start {
            if start >= route.body.len() {
                let head = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    route.body.len()
                );
                socket.write_all(head.as_bytes()).await?;
                socket.flush().await?;
                return Ok(());
            }
            let slice = &route.body[start..];
            let head = format!(
                "HTTP/1.1 206 Partial Content\r\n{tag}Content-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                slice.len(),
                start,
                route.body.len() - 1,
                route.body.len()
            );
            socket.write_all(head.as_bytes()).await?;
            socket.write_all(slice).await?;
            socket.flush().await?;
            return Ok(());
        }

        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
            route.body.len()
        );
        socket.write_all(head.as_bytes()).await?;
        socket.write_all(&route.body).await?;
        socket.flush().await?;
        Ok(())
    }

    async fn write_status_only(socket: &mut TcpStream, status: u16) -> std::io::Result<()> {
        let head =
            format!("HTTP/1.1 {status} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        socket.write_all(head.as_bytes()).await?;
        socket.flush().await?;
        Ok(())
    }

    fn parse_range_start(value: &str) -> Option<usize> {
        value
            .strip_prefix("bytes=")?
            .strip_suffix('-')?
            .parse::<usize>()
            .ok()
    }

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestDir {
        root: PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
            let root = std::env::temp_dir().join(format!(
                "opencore-download-test-{}-{id}",
                std::process::id()
            ));
            std::fs::create_dir_all(&root).unwrap();
            Self { root }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.root.join(name)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            clear_readonly_recursive(&self.root);
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn clear_readonly_recursive(path: &Path) {
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return;
        };
        if meta.is_dir() {
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.flatten() {
                    clear_readonly_recursive(&entry.path());
                }
            }
        } else {
            let _ = clear_readonly(path);
        }
    }

    #[cfg(unix)]
    fn is_readonly(path: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        let metadata = std::fs::metadata(path).unwrap();
        metadata.permissions().mode() & 0o222 == 0
    }

    #[cfg(not(unix))]
    fn is_readonly(path: &Path) -> bool {
        std::fs::metadata(path).unwrap().permissions().readonly()
    }

    fn sha1_hex(data: &[u8]) -> String {
        let mut hasher = Sha1::new();
        hasher.update(data);
        hex_lower(&hasher.finalize())
    }

    fn sha256_hex(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        hex_lower(&hasher.finalize())
    }

    fn sha512_hex(data: &[u8]) -> String {
        let mut hasher = Sha512::new();
        hasher.update(data);
        hex_lower(&hasher.finalize())
    }

    #[tokio::test]
    async fn progress_counts_only_bytes_transferred_by_this_install() {
        let server = MockServer::start().await;
        server.route("/body", MockRoute::ok(b"123456789".to_vec()));
        let dir = TestDir::new();
        let dest = dir.path("body");
        std::fs::write(part_path(&dest), b"123").unwrap();
        let bytes = Arc::new(AtomicU64::new(0));
        let downloader = Downloader::with_default_config()
            .unwrap()
            .with_byte_counter(bytes.clone());
        downloader
            .download(DownloadRequest::new(&dest, [server.url("/body")]))
            .await
            .unwrap();
        assert_eq!(bytes.load(Ordering::Relaxed), 6);
    }

    #[tokio::test]
    async fn downloads_verifies_hashes_and_sets_readonly() {
        let server = MockServer::start().await;
        let body = b"hello opencore downloader".to_vec();
        server.route("/file.bin", MockRoute::ok(body.clone()));
        let expected_sha1 = sha1_hex(&body);
        let expected_sha256 = sha256_hex(&body);
        let expected_sha512 = sha512_hex(&body);
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();

        let result = downloader
            .download(
                DownloadRequest::new(&dest, [server.url("/file.bin")])
                    .with_sha1(expected_sha1.clone())
                    .with_sha256(expected_sha256.clone())
                    .with_sha512(expected_sha512.clone())
                    .with_expected_size(body.len() as u64),
            )
            .await
            .unwrap();

        assert_eq!(result.bytes, body.len() as u64);
        assert_eq!(result.sha1.as_deref(), Some(expected_sha1.as_str()));
        assert_eq!(result.sha256.as_deref(), Some(expected_sha256.as_str()));
        assert_eq!(result.sha512.as_deref(), Some(expected_sha512.as_str()));
        assert_eq!(result.resumed_from, 0);
        assert_eq!(result.source, server.url("/file.bin"));
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(is_readonly(&dest));
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn falls_back_to_next_source_on_http_failure() {
        let server = MockServer::start().await;
        server.route("/broken", MockRoute::status(503));
        let body = b"from second mirror".to_vec();
        server.route("/ok", MockRoute::ok(body.clone()));
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();

        let result = downloader
            .download(DownloadRequest::new(
                &dest,
                [server.url("/broken"), server.url("/ok")],
            ))
            .await
            .unwrap();

        assert_eq!(result.source, server.url("/ok"));
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }

    #[tokio::test]
    async fn reports_all_sources_failed() {
        let server = MockServer::start().await;
        server.route("/broken", MockRoute::status(503));
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();

        let err = downloader
            .download(DownloadRequest::new(
                &dest,
                [
                    server.url("/broken"),
                    server.url("/missing"),
                    server.url("/broken"),
                ],
            ))
            .await
            .unwrap_err();

        match err {
            DownloadError::AllSourcesFailed { failures } => {
                assert_eq!(failures.len(), 3);
                assert_eq!(failures[0].kind, SourceFailureKind::Http { status: 503 });
                assert_eq!(failures[1].kind, SourceFailureKind::Http { status: 404 });
            }
            other => panic!("unexpected error: {other}"),
        }
        assert!(!dest.exists());
    }

    #[tokio::test]
    async fn falls_back_on_checksum_mismatch() {
        let server = MockServer::start().await;
        server.route("/wrong", MockRoute::ok(b"tampered payload".to_vec()));
        let good = b"the real payload".to_vec();
        server.route("/right", MockRoute::ok(good.clone()));
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();
        let expected_sha256 = sha256_hex(&good);

        let result = downloader
            .download(
                DownloadRequest::new(&dest, [server.url("/wrong"), server.url("/right")])
                    .with_sha256(expected_sha256),
            )
            .await
            .unwrap();

        assert_eq!(result.source, server.url("/right"));
        assert_eq!(std::fs::read(&dest).unwrap(), good);
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn checksum_mismatch_removes_partial_file() {
        let server = MockServer::start().await;
        server.route("/wrong", MockRoute::ok(b"tampered payload".to_vec()));
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();
        let expected_sha1 = sha1_hex(b"the real payload");

        let err = downloader
            .download(
                DownloadRequest::new(&dest, [server.url("/wrong")])
                    .with_sha1(expected_sha1.clone()),
            )
            .await
            .unwrap_err();

        match err {
            DownloadError::AllSourcesFailed { failures } => match &failures[0].kind {
                SourceFailureKind::ChecksumMismatch { expected, actual } => {
                    assert_eq!(expected, &expected_sha1);
                    assert_ne!(actual, &expected_sha1);
                }
                other => panic!("unexpected failure: {other:?}"),
            },
            other => panic!("unexpected error: {other}"),
        }
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn falls_back_on_sha512_mismatch() {
        let server = MockServer::start().await;
        server.route("/wrong", MockRoute::ok(b"tampered payload".to_vec()));
        let good = b"the real payload".to_vec();
        server.route("/right", MockRoute::ok(good.clone()));
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();

        let result = downloader
            .download(
                DownloadRequest::new(&dest, [server.url("/wrong"), server.url("/right")])
                    .with_sha512(sha512_hex(&good)),
            )
            .await
            .unwrap();

        assert_eq!(result.source, server.url("/right"));
        assert_eq!(std::fs::read(&dest).unwrap(), good);
    }

    #[tokio::test]
    async fn small_incomplete_first_frame_is_resumable_and_counted_once() {
        let server = MockServer::start().await;
        let body = vec![41; 4096];
        server.route("/small", MockRoute::ok(body.clone()).drop_first_after(736));
        let dir = TestDir::new();
        let dest = dir.path("small.bin");
        let counter = Arc::new(AtomicU64::new(0));
        let downloader = Downloader::with_default_config()
            .unwrap()
            .with_byte_counter(counter.clone());
        let request = DownloadRequest::new(&dest, [server.url("/small")])
            .with_sha256(sha256_hex(&body))
            .with_expected_size(body.len() as u64);
        assert_eq!(
            downloader.download_batch(vec![request], 1).await.unwrap(),
            4096
        );
        assert_eq!(server.range_headers(), ["bytes=736-"]);
        assert_eq!(counter.load(Ordering::Relaxed), 4096);
        assert_eq!(std::fs::read(dest).unwrap(), body);
    }

    #[tokio::test]
    async fn interrupted_chunked_response_flushes_buffer_before_range_retry() {
        let server = MockServer::start().await;
        let body = vec![71u8; 40_000];
        server.route(
            "/chunks",
            MockRoute {
                chunked: true,
                ..MockRoute::ok(body.clone()).drop_first_after(4097)
            },
        );
        let dir = TestDir::new();
        let dest = dir.path("chunks.bin");
        let downloader = Downloader::with_default_config().unwrap();
        let request = || {
            DownloadRequest::new(&dest, [server.url("/chunks")])
                .with_sha256(sha256_hex(&body))
                .with_expected_size(body.len() as u64)
        };
        assert!(downloader.download(request()).await.is_err());
        assert!(!dest.exists());
        assert_eq!(std::fs::read(part_path(&dest)).unwrap(), body[..4097]);
        let result = downloader.download(request()).await.unwrap();
        assert_eq!(result.resumed_from, 4097);
        assert_eq!(server.range_headers(), ["bytes=4097-"]);
        assert_eq!(std::fs::read(dest).unwrap(), body);
    }

    #[tokio::test]
    async fn unpinned_single_stream_requires_a_strong_validator() {
        for tag in [Some("\"one\""), Some("W/\"one\""), None] {
            let server = MockServer::start().await;
            let dir = TestDir::new();
            let dest = dir.path("pack");
            let body = vec![42; 4096];
            server.route(
                "/pack",
                MockRoute {
                    tag,
                    ..MockRoute::ok(body.clone()).drop_first_after(736)
                },
            );
            let request =
                DownloadRequest::new(&dest, [server.url("/pack")]).with_expected_size(4096);
            let client = Downloader::with_default_config()
                .unwrap()
                .for_resources()
                .unwrap();
            assert!(client.download(request.clone()).await.is_err());
            let result = client.download(request).await.unwrap();
            let strong = tag == Some("\"one\"");
            assert_eq!(
                server.shared.conditional.load(Ordering::SeqCst),
                usize::from(strong)
            );
            assert_eq!(result.resumed_from, if strong { 736 } else { 0 });
            assert_eq!(std::fs::read(dest).unwrap(), body);
        }
    }

    #[tokio::test]
    async fn resumes_partial_download_with_range() {
        let server = MockServer::start().await;
        let body: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        server.route(
            "/resume",
            MockRoute::ok(body.clone()).drop_first_after(40_000),
        );
        let dir = TestDir::new();
        let dest = dir.path("resume.bin");
        let downloader = Downloader::with_default_config().unwrap();
        let request = || {
            DownloadRequest::new(&dest, [server.url("/resume")])
                .with_sha256(sha256_hex(&body))
                .with_expected_size(body.len() as u64)
        };

        let err = downloader.download(request()).await.unwrap_err();
        assert!(matches!(err, DownloadError::AllSourcesFailed { .. }));
        let part = part_path(&dest);
        let partial_len = std::fs::metadata(&part).unwrap().len();
        assert!(
            partial_len > 0 && partial_len < body.len() as u64,
            "partial_len={partial_len}"
        );

        let result = downloader.download(request()).await.unwrap();
        assert_eq!(result.resumed_from, partial_len);
        assert_eq!(result.bytes, body.len() as u64);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(server
            .range_headers()
            .iter()
            .any(|header| header == &format!("bytes={partial_len}-")));
        assert!(!part.exists());
    }

    #[tokio::test]
    async fn restarts_cleanly_when_server_ignores_range() {
        let server = MockServer::start().await;
        let body = b"complete fresh body".to_vec();
        server.route("/ignore", MockRoute::ok(body.clone()).ignoring_range());
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let part = part_path(&dest);
        std::fs::write(&part, b"stale partial").unwrap();
        let downloader = Downloader::with_default_config().unwrap();

        let result = downloader
            .download(
                DownloadRequest::new(&dest, [server.url("/ignore")]).with_sha1(sha1_hex(&body)),
            )
            .await
            .unwrap();

        assert_eq!(result.resumed_from, 0);
        assert_eq!(result.bytes, body.len() as u64);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(!part.exists());
    }

    #[tokio::test]
    async fn restarts_from_scratch_on_range_not_satisfiable() {
        let server = MockServer::start().await;
        let body = b"small body".to_vec();
        server.route("/416", MockRoute::ok(body.clone()));
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let part = part_path(&dest);
        std::fs::write(&part, vec![b'x'; 64]).unwrap();
        let downloader = Downloader::with_default_config().unwrap();

        let result = downloader
            .download(
                DownloadRequest::new(&dest, [server.url("/416")]).with_sha256(sha256_hex(&body)),
            )
            .await
            .unwrap();

        assert_eq!(result.resumed_from, 0);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(server.range_headers(), vec!["bytes=64-".to_string()]);
        assert!(!part.exists());
    }

    #[tokio::test]
    async fn overwrites_existing_readonly_destination() {
        let server = MockServer::start().await;
        let first = b"first version".to_vec();
        let second = b"second version".to_vec();
        server.route("/v1", MockRoute::ok(first));
        server.route("/v2", MockRoute::ok(second.clone()));
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();

        downloader
            .download(DownloadRequest::new(&dest, [server.url("/v1")]))
            .await
            .unwrap();
        assert!(is_readonly(&dest));

        downloader
            .download(DownloadRequest::new(&dest, [server.url("/v2")]))
            .await
            .unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), second);
        assert!(is_readonly(&dest));
    }

    #[tokio::test]
    async fn download_many_runs_concurrently_and_preserves_order() {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        let mut requests = Vec::new();
        for index in 0..3 {
            let path = format!("/many/{index}");
            let body = format!("payload-{index}").into_bytes();
            server.route(&path, MockRoute::ok(body.clone()).delayed(120));
            let dest = dir.path(&format!("many-{index}.bin"));
            requests
                .push(DownloadRequest::new(dest, [server.url(&path)]).with_sha1(sha1_hex(&body)));
        }
        let downloader = Downloader::new(DownloaderConfig {
            max_concurrency: 3,
            ..DownloaderConfig::default()
        })
        .unwrap();

        let results = downloader.download_many(requests).await;
        assert_eq!(results.len(), 3);
        for (index, result) in results.into_iter().enumerate() {
            let result = result.unwrap();
            assert_eq!(
                result.path.file_name().and_then(|name| name.to_str()),
                Some(format!("many-{index}.bin").as_str())
            );
            assert_eq!(
                std::fs::read(&result.path).unwrap(),
                format!("payload-{index}").into_bytes()
            );
        }
        assert!(
            server.max_active() >= 2,
            "expected concurrent requests, max_active={}",
            server.max_active()
        );
    }

    #[tokio::test]
    async fn a_slow_first_request_does_not_block_a_free_slot() {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        let gate = Arc::new(tokio::sync::Notify::new());
        server.route(
            "/slow",
            MockRoute {
                gate: Some(gate.clone()),
                ..MockRoute::ok(b"a".to_vec())
            },
        );
        server.route("/fast", MockRoute::ok(b"b".to_vec()));
        server.route("/next", MockRoute::ok(b"c".to_vec()));
        let downloader = Downloader::new(DownloaderConfig {
            max_concurrency: 2,
            ..DownloaderConfig::default()
        })
        .unwrap();
        let requests = ["slow", "fast", "next"]
            .map(|id| DownloadRequest::new(dir.path(id), [server.url(&format!("/{id}"))]));
        let release_first = async {
            // The third file must be published before the first can complete.
            tokio::time::timeout(Duration::from_secs(5), async {
                while !dir.path("next").is_file() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .expect("idle slot blocked behind the first file");
            assert!(!dir.path("slow").exists());
            gate.notify_one();
        };
        let (results, ()) = tokio::join!(downloader.download_many(requests.into()), release_first);
        assert_eq!(results.len(), 3);
        for (result, id) in results.into_iter().zip(["slow", "fast", "next"]) {
            assert_eq!(result.unwrap().path, dir.path(id));
        }
        assert!(server.max_active() <= 2);
    }

    #[tokio::test]
    async fn measured_small_files_switch_sources_then_cool_down_a_bad_mirror() {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        let client = Downloader::with_default_config().unwrap();
        client
            .mirrors
            .use_loopback(server.url("/o/"), server.url("/m/"), true);
        for i in 0..5 {
            server.route(
                &format!("/o/{i}"),
                MockRoute {
                    delay_ms: 60,
                    ..MockRoute::ok(b"real".to_vec())
                },
            );
            server.route(
                &format!("/m/{i}"),
                MockRoute::ok(if i == 3 { b"fake" } else { b"real" }.to_vec()),
            );
            let req =
                DownloadRequest::new(dir.path(&i.to_string()), [server.url(&format!("/o/{i}"))])
                    .with_sha256(sha256_hex(b"real"))
                    .with_expected_size(4);
            client.download(req).await.unwrap();
        }
        assert_eq!(
            *server.shared.request_paths.lock().unwrap(),
            ["/o/0", "/m/1", "/m/2", "/m/3", "/o/3", "/o/4"]
        );
    }

    #[tokio::test]
    async fn probes_large_files_once_and_reuses_the_faster_source() {
        for mirror_wins in [true, false] {
            let server = MockServer::start().await;
            let dir = TestDir::new();
            let client = Downloader::with_default_config().unwrap();
            client
                .mirrors
                .use_loopback(server.url("/o/"), server.url("/m/"), true);
            let size = selection::LARGE;
            let body = vec![7; size as usize];
            let digest = sha256_hex(&body);
            let count = Arc::new(AtomicU64::new(0));
            let client = client.with_byte_counter(count.clone());
            for mirror in [false, true] {
                server.route(
                    if mirror { "/m/x" } else { "/o/x" },
                    MockRoute {
                        delay_ms: if mirror == mirror_wins { 0 } else { 180 },
                        ..MockRoute::ok(body.clone())
                    },
                );
            }
            for path in ["first", "second"] {
                let req = DownloadRequest::new(dir.path(path), [server.url("/o/x")])
                    .with_expected_size(size)
                    .with_sha256(digest.clone());
                let done = client.download(req).await.unwrap();
                assert_eq!(done.source.ends_with("/m/x"), mirror_wins);
            }
            assert_eq!(count.load(Ordering::Relaxed), size * 2);
            assert_eq!(server.shared.request_paths.lock().unwrap().len(), 4);
            assert_eq!(client.slots.available_permits(), client.request_budget());
        }
    }

    #[tokio::test]
    async fn mirrors_prefer_verified_bytes_then_fall_back_to_origin() {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        let host = Downloader::with_default_config().unwrap();
        let direct = host.for_resources().unwrap();
        host.mirrors
            .use_loopback(server.url("/original/"), server.url("/mirror/"), false);
        server.route("/mirror/a", MockRoute::ok(b"good".to_vec()));
        server.route("/mirror/b", MockRoute::ok(b"fake".to_vec()));
        for name in ["a", "b", "c", "d"] {
            let origin = format!("/original/{name}");
            server.route(&origin, MockRoute::ok(b"good".to_vec()));
            let req = DownloadRequest::new(dir.path(name), [server.url(&origin)])
                .with_expected_size(4)
                .with_sha256(sha256_hex(b"good"));
            if name == "d" {
                host.configure_mirrors("").unwrap();
            }
            let client = if name == "c" { &host } else { &direct };
            let done = client.download(req).await.unwrap();
            assert_eq!(std::fs::read(done.path).unwrap(), b"good");
        }
        assert_eq!(
            *server.shared.request_paths.lock().unwrap(),
            [
                "/mirror/a",
                "/mirror/b",
                "/original/b",
                "/mirror/c",
                "/original/c",
                "/original/d"
            ]
        );
    }

    #[tokio::test]
    async fn tracks_current_batch_prefixes_and_retries_without_recounting() {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        let tracker = Arc::new(BatchTracker::default());
        let counter = Arc::new(AtomicU64::new(0));
        let client = Downloader::with_default_config()
            .unwrap()
            .with_batch_tracker(tracker.clone())
            .with_byte_counter(counter.clone());
        let gate = Arc::new(tokio::sync::Notify::new());
        server.route("/one", MockRoute::ok(b"one".to_vec()));
        server.route(
            "/two",
            MockRoute {
                gate: Some(gate.clone()),
                ..MockRoute::ok(b"two".to_vec())
            },
        );
        let dest = dir.path("two.jar");
        std::fs::write(part_path(&dest), b"t").unwrap();
        let jobs = vec![
            DownloadRequest::new(dir.path("one.jar"), [server.url("/one")]).with_expected_size(3),
            DownloadRequest::new(&dest, [server.url("/two")])
                .with_expected_size(3)
                .with_sha256(sha256_hex(b"two")),
        ];
        let check = async {
            while tracker.snapshot().completed == 0 {
                tokio::task::yield_now().await;
            }
            let s = tracker.snapshot();
            assert_eq!(
                (s.stage, s.completed, s.active, s.files),
                (BatchStage::Pack, 1, 1, 2)
            );
            assert_eq!(s.current_file, "two.jar");
            assert_eq!(s.total_bytes, Some(6));
            gate.notify_one();
        };
        let (done, ()) = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(client.download_stage(BatchStage::Pack, jobs, 2), check)
        })
        .await
        .unwrap();
        assert_eq!(done.unwrap(), 6);
        assert_eq!(counter.load(Ordering::Relaxed), 5);
        let s = tracker.snapshot();
        assert_eq!((s.completed, s.active, s.ready_bytes), (2, 0, 6));
        client.set_stage(BatchStage::Extracting);
        assert_eq!(tracker.snapshot().files, 0);
        assert!(tracker.snapshot().current_file.is_empty());
    }

    #[tokio::test]
    async fn batch_retries_only_interrupted_transfers_and_counts_complete_files_once() {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        let body = vec![0x2d; 120_000];
        server.route("/a", MockRoute::ok(b"ok".to_vec()));
        server.route("/b", MockRoute::ok(body.clone()).drop_first_after(50_000));
        let counter = Arc::new(AtomicU64::new(0));
        let tracker = Arc::new(BatchTracker::default());
        let downloader = Downloader::with_default_config()
            .unwrap()
            .with_batch_tracker(tracker.clone())
            .with_byte_counter(counter.clone());
        let requests = vec![
            DownloadRequest::new(dir.path("a"), [server.url("/a")]),
            DownloadRequest::new(dir.path("b"), [server.url("/b")]).with_sha256(sha256_hex(&body)),
        ];
        assert_eq!(
            downloader.download_batch(requests, 2).await.unwrap(),
            120_002
        );
        assert_eq!(std::fs::read(dir.path("b")).unwrap(), body);
        assert_eq!(counter.load(Ordering::Relaxed), 120_002);
        let s = tracker.snapshot();
        assert_eq!(
            (s.completed, s.files, s.ready_bytes, s.total_bytes),
            (2, 2, 120_002, None)
        );
        assert_eq!(server.range_headers().len(), 1);
        assert_eq!(server.shared.request_paths.lock().unwrap().len(), 3);
        assert_eq!(downloader.download_batch(vec![], 2).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn batch_keeps_input_error_order_without_retrying_bad_digests_or_http_errors() {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        server.route("/bad", MockRoute::ok(b"bad".to_vec()).delayed(20));
        server.route("/missing", MockRoute::status(404));
        let downloader = Downloader::with_default_config().unwrap();
        let requests = vec![
            DownloadRequest::new(dir.path("bad"), [server.url("/bad")]).with_sha1(sha1_hex(b"ok")),
            DownloadRequest::new(dir.path("missing"), [server.url("/missing")]),
        ];
        let err = downloader.download_batch(requests, 2).await.unwrap_err();
        assert!(matches!(err, DownloadError::AllSourcesFailed { failures }
            if matches!(failures[0].kind, SourceFailureKind::ChecksumMismatch { .. })));
        assert_eq!(server.shared.request_paths.lock().unwrap().len(), 2);
        assert!(!dir.path("bad").exists());
        assert!(!part_path(&dir.path("bad")).exists());
    }

    #[tokio::test]
    async fn rejects_request_without_sources() {
        let dir = TestDir::new();
        let dest = dir.path("file.bin");
        let downloader = Downloader::with_default_config().unwrap();
        let err = downloader
            .download(DownloadRequest::new(&dest, Vec::<String>::new()))
            .await
            .unwrap_err();
        assert!(matches!(err, DownloadError::NoSources));
    }

    #[tokio::test]
    async fn fetches_text_documents_through_shared_client() {
        let server = MockServer::start().await;
        server.route("/manifest.json", MockRoute::ok(br#"{"ok":true}"#.to_vec()));
        let downloader = Downloader::with_default_config().unwrap();
        assert_eq!(
            downloader
                .fetch_text(&server.url("/manifest.json"))
                .await
                .unwrap(),
            r#"{"ok":true}"#
        );
        let err = downloader
            .fetch_text(&server.url("/missing"))
            .await
            .unwrap_err();
        assert!(matches!(err, DownloadError::AllSourcesFailed { .. }));
    }
}
