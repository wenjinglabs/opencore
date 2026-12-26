//! R1d benchmarks: streaming download heap peak (< 32 MB) and cold instance scan (< 50 ms).

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use opencore_engine::{
    DownloadProgress, DownloadRequest, Downloader, DownloaderConfig, InstanceScanner,
};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct CountingAllocator;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn record_alloc(size: usize) {
    let current = CURRENT.fetch_add(size, Ordering::SeqCst) + size;
    PEAK.fetch_max(current, Ordering::SeqCst);
}

fn record_dealloc(size: usize) {
    CURRENT.fetch_sub(size, Ordering::SeqCst);
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            record_alloc(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        record_dealloc(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            record_dealloc(layout.size());
            record_alloc(new_size);
        }
        new_ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            record_alloc(layout.size());
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

fn test_dir(label: &str) -> PathBuf {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let root =
        std::env::temp_dir().join(format!("opencore-r1d-{label}-{}-{id}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    root
}

fn cleanup_dir(path: &Path) {
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let child = entry.path();
            if child.is_dir() {
                cleanup_dir(&child);
            } else {
                clear_readonly(&child);
                let _ = fs::remove_file(&child);
            }
        }
    }
    let _ = fs::remove_dir_all(path);
}

#[cfg(unix)]
fn clear_readonly(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o644));
}

#[cfg(not(unix))]
#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_readonly(false);
        let _ = fs::set_permissions(path, perms);
    }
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

#[derive(Clone, Copy, PartialEq)]
enum Pace {
    Free,
    PerRequest,
    Shared,
    Variable,
    Small { mixed: bool },
}

impl Pace {
    fn size(self, index: usize, default: u64) -> u64 {
        if matches!(self, Self::Small { mixed: true }) {
            // Same total bytes and request cost as uniform 16 KiB assets.
            [32, 2, 6, 24][index / 24 % 4] * 1024
        } else {
            default
        }
    }
}

#[derive(Default)]
struct DelayedRequests {
    bandwidth: tokio::sync::Mutex<()>,
    active: AtomicUsize,
    peak: AtomicUsize,
}

struct StreamingServer {
    delayed: Arc<DelayedRequests>,
    addr: std::net::SocketAddr,
    task: tokio::task::JoinHandle<()>,
}

impl StreamingServer {
    async fn start(file_count: usize, file_size: u64) -> Self {
        Self::start_profile(file_count, file_size, 0, false, Pace::Free).await
    }

    async fn start_profile(
        file_count: usize,
        file_size: u64,
        slow_stride: usize,
        chunked: bool,
        pace: Pace,
    ) -> Self {
        static CHUNK: [u8; 64 * 1024] = [0x5a; 64 * 1024];
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let delayed = Arc::new(DelayedRequests::default());
        let counter = delayed.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let counter = counter.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 1024];
                    while !buf.windows(4).any(|window| window == b"\r\n\r\n") {
                        match socket.read(&mut tmp).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&tmp[..n]),
                        }
                    }
                    let text = String::from_utf8_lossy(&buf);
                    let path = text
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let Some(index) = path
                        .strip_prefix("/file/")
                        .and_then(|value| value.parse::<usize>().ok())
                    else {
                        return;
                    };
                    if index >= file_count {
                        return;
                    }
                    let file_size = pace.size(index, file_size);
                    let small = matches!(pace, Pace::Small { .. });
                    if small || (slow_stride > 0 && index.is_multiple_of(slow_stride)) {
                        // Count only the time spent waiting for a response. A fast
                        // socket close can otherwise overlap the next request.
                        let active = counter.active.fetch_add(1, Ordering::Relaxed) + 1;
                        counter.peak.fetch_max(active, Ordering::Relaxed);
                        tokio::time::sleep(Duration::from_millis(if small { 20 } else { 100 }))
                            .await;
                        counter.active.fetch_sub(1, Ordering::Relaxed);
                    }
                    if chunked {
                        // Make HTTP frames small, independently of TCP packet coalescing.
                        const HEADER: &[u8] = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
                        let mut block = Vec::new();
                        for _ in 0..32 {
                            block.extend_from_slice(b"800\r\n");
                            block.extend_from_slice(&CHUNK[..2048]);
                            block.extend_from_slice(b"\r\n");
                        }
                        assert_eq!(file_size % 65536, 0);
                        socket.write_all(HEADER).await.unwrap();
                        for _ in 0..file_size / 65536 {
                            socket.write_all(&block).await.unwrap();
                        }
                        socket.write_all(b"0\r\n\r\n").await.unwrap();
                        return;
                    }
                    let range = text.lines().find_map(|line| {
                        let (key, value) = line.split_once(':')?;
                        if file_count != 1 || !key.eq_ignore_ascii_case("range") {
                            return None;
                        }
                        let (a, b) = value.trim().strip_prefix("bytes=")?.split_once('-')?;
                        Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?))
                    });
                    let (head, mut remaining) = if let Some((start, end)) = range {
                        assert!(start <= end && end < file_size);
                        let size = end - start + 1;
                        (format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{file_size}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"), size)
                    } else {
                        (format!("HTTP/1.1 200 OK\r\nContent-Length: {file_size}\r\nConnection: close\r\n\r\n"), file_size)
                    };
                    if socket.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }
                    let paced = !small && pace != Pace::Free;
                    let shared = pace == Pace::Shared
                        || (pace == Pace::Variable
                            && range
                                .is_some_and(|(start, _)| (6..18).contains(&(start / 1048576))));
                    if paced {
                        let active = counter.active.fetch_add(1, Ordering::Relaxed) + 1;
                        counter.peak.fetch_max(active, Ordering::Relaxed);
                    }
                    while remaining > 0 {
                        let n = remaining.min(CHUNK.len() as u64) as usize;
                        if paced {
                            // One token per 64 KiB, either per request or shared by all
                            // connections. Change bottlenecks halfway through the test file.
                            let _token = if shared {
                                Some(counter.bandwidth.lock().await)
                            } else {
                                None
                            };
                            tokio::time::sleep(Duration::from_millis(3)).await;
                            if remaining == n as u64 {
                                counter.active.fetch_sub(1, Ordering::Relaxed);
                            }
                        }
                        if socket.write_all(&CHUNK[..n]).await.is_err() {
                            return;
                        }
                        remaining -= n as u64;
                    }
                    let _ = socket.flush().await;
                });
            }
        });
        Self {
            delayed,
            addr,
            task,
        }
    }

    fn url(&self, index: usize) -> String {
        format!("http://{}/file/{index}", self.addr)
    }
}

impl Drop for StreamingServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_download_heap_peak_stays_below_32mb() {
    const FILE_COUNT: usize = 6;
    const FILE_SIZE: u64 = 6 * 1024 * 1024; // 36 MB total, larger than the 32 MB budget
    let server = StreamingServer::start(FILE_COUNT, FILE_SIZE).await;
    let dir = test_dir("download-mem");
    let expected_sha256 = {
        let mut hasher = Sha256::new();
        let chunk = [0x5a_u8; 64 * 1024];
        let mut remaining = FILE_SIZE;
        while remaining > 0 {
            let n = remaining.min(chunk.len() as u64) as usize;
            hasher.update(&chunk[..n]);
            remaining -= n as u64;
        }
        hex_lower(&hasher.finalize())
    };
    let requests: Vec<DownloadRequest> = (0..FILE_COUNT)
        .map(|index| {
            DownloadRequest::new(dir.join(format!("file-{index}.bin")), [server.url(index)])
                .with_sha256(expected_sha256.clone())
                .with_expected_size(FILE_SIZE)
        })
        .collect();
    let downloader = Downloader::new(DownloaderConfig {
        max_concurrency: FILE_COUNT,
        ..DownloaderConfig::default()
    })
    .unwrap();

    let baseline = CURRENT.load(Ordering::SeqCst);
    PEAK.store(baseline, Ordering::SeqCst);
    let started = Instant::now();
    let results = downloader.download_many(requests).await;
    let elapsed = started.elapsed();
    let peak_delta = PEAK.load(Ordering::SeqCst).saturating_sub(baseline);
    cleanup_dir(&dir);
    eprintln!(
        "[r1d_bench] concurrent download: total={}MB peak_heap_delta={}KB elapsed={:?}",
        (FILE_COUNT as u64 * FILE_SIZE) / (1024 * 1024),
        peak_delta / 1024,
        elapsed
    );

    assert!(
        results.iter().all(Result::is_ok),
        "downloads failed: {results:?}"
    );
    assert!(
        peak_delta < 32 * 1024 * 1024,
        "streaming download peak heap delta was {peak_delta} bytes (budget 32 MB)"
    );
    assert!(
        elapsed < Duration::from_secs(3),
        "streaming 36 MB download took {elapsed:?}"
    );
}

#[test]
fn cold_instance_scan_stays_below_50ms() {
    const INSTANCE_COUNT: usize = 64;
    let root = test_dir("scan");
    let instances = root.join("instances");
    for index in 0..INSTANCE_COUNT {
        let dir = instances.join(format!("inst-{index:03}"));
        fs::create_dir_all(&dir).unwrap();
        let json = format!(
            r#"{{"id":"1.20.1-inst-{index:03}","name":"Instance {index}","mcVersion":"1.20.1","loader":"fabric","loaderVersion":"0.16.10"}}"#
        );
        fs::write(dir.join("instance.json"), json).unwrap();
    }
    let scanner = InstanceScanner::new(&root);
    let started = Instant::now();
    let found = scanner.scan().unwrap();
    let elapsed = started.elapsed();
    cleanup_dir(&root);
    eprintln!("[r1d_bench] cold scan: instances={INSTANCE_COUNT} elapsed={elapsed:?}");

    assert_eq!(found.len(), INSTANCE_COUNT);
    assert!(
        elapsed < Duration::from_millis(50),
        "cold scan of {INSTANCE_COUNT} instances took {elapsed:?} (budget 50 ms)"
    );
}

/// Loopback only. Run in isolation because the allocator counters are process-wide.
/// Each result includes destination durability and SHA-256 verification.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "manual transfer profile: run with --ignored --nocapture --test-threads=1"]
async fn profile_transfer_workloads() {
    for (label, count, size, slots, slow_stride) in [
        ("serial", 16, 4096, 1, 1),
        (
            "parallel",
            16,
            4096,
            DownloaderConfig::default().max_concurrency,
            1,
        ),
        ("mixed", 24, 4096, 4, 4),
        ("assets", 1024, 1024, 8, 0),
        ("small_uniform", 192, 16384, 8, 0),
        ("small_mixed", 192, 16384, 8, 0),
        ("bulk", 8, 16 * 1024 * 1024, 8, 0),
        ("chunked", 8, 2 * 1024 * 1024, 8, 0),
        ("single_stream", 1, 16 * 1024 * 1024, 1, 0),
        ("segmented", 1, 16 * 1024 * 1024, 4, 0),
        ("shared_stream", 1, 16 * 1024 * 1024, 1, 0),
        ("shared_ranges", 1, 16 * 1024 * 1024, 4, 0),
        ("variable_link", 1, 32 * 1024 * 1024, 4, 0),
        ("adaptive_assets", 64, 256 * 1024, 8, 0),
        ("local_stream", 1, 64 * 1024 * 1024, 1, 0),
        ("local_ranges", 1, 64 * 1024 * 1024, 4, 0),
    ] {
        let pace = match label {
            "single_stream" | "segmented" | "adaptive_assets" => Pace::PerRequest,
            "shared_stream" | "shared_ranges" => Pace::Shared,
            "variable_link" => Pace::Variable,
            "small_uniform" | "small_mixed" => Pace::Small {
                mixed: label == "small_mixed",
            },
            _ => Pace::Free,
        };
        let server =
            StreamingServer::start_profile(count, size, slow_stride, label == "chunked", pace)
                .await;
        let dir = test_dir(label);
        let mut digests = std::collections::BTreeMap::new();
        for index in 0..count {
            let len = pace.size(index, size);
            digests
                .entry(len)
                .or_insert_with(|| hex_lower(&Sha256::digest(vec![0x5a; len as usize])));
        }
        let downloader = Downloader::new(DownloaderConfig {
            max_concurrency: slots,
            ..DownloaderConfig::default()
        })
        .unwrap();
        let baseline = CURRENT.load(Ordering::SeqCst);
        PEAK.store(baseline, Ordering::SeqCst);
        let requests: Vec<_> = (0..count)
            .map(|index| {
                let len = pace.size(index, size);
                DownloadRequest::new(dir.join(format!("file-{index}.bin")), [server.url(index)])
                    .with_sha256(digests[&len].clone())
                    .with_expected_size(len)
            })
            .collect();
        let started = Instant::now();
        let mut changes = Vec::new();
        let bytes: u64 = if count == 1 {
            let progress = DownloadProgress::default();
            let transfer =
                downloader.download_limited(requests.into_iter().next().unwrap(), size, &progress);
            tokio::pin!(transfer);
            let mut timer = tokio::time::interval(Duration::from_millis(5));
            loop {
                let finished = tokio::select! {
                    result = &mut transfer => Some(result.unwrap()),
                    _ = timer.tick() => None,
                };
                let (written, total, width) = progress.snapshot();
                if total > 0 && changes.last().is_none_or(|&(_, last)| last != width) {
                    assert!((1..=slots).contains(&width));
                    changes.push((written / 1048576, width));
                }
                if let Some(result) = finished {
                    assert_eq!(result.source, server.url(0));
                    assert_eq!(written, size);
                    break result.bytes;
                }
            }
        } else if label == "assets" || matches!(pace, Pace::Small { .. }) {
            downloader.download_batch(requests, 2).await.unwrap()
        } else {
            downloader
                .download_many(requests)
                .await
                .into_iter()
                .enumerate()
                .map(|(index, item)| {
                    let result = item.unwrap();
                    assert_eq!(result.source, server.url(index));
                    result.bytes
                })
                .sum()
        };
        let elapsed = started.elapsed();
        let peak = PEAK.load(Ordering::SeqCst).saturating_sub(baseline);
        assert_eq!(bytes, count as u64 * size);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), count);
        let delayed_peak = server.delayed.peak.load(Ordering::Relaxed);
        assert!(delayed_peak <= slots);
        if !changes.is_empty() {
            eprintln!("[widths] {label} (MiB, lanes) {changes:?}");
        }
        if pace != Pace::Free {
            assert!(delayed_peak >= slots.min(2));
            if label == "segmented" {
                assert_eq!(delayed_peak, slots);
            }
            assert!(peak < 32 * 1024 * 1024);
        }
        if slow_stride == 1 {
            assert!(delayed_peak >= slots.min(2));
        }
        eprintln!(
            "[transfer] {label} count={count} bytes={bytes} elapsed_ms={:.2} peak_kib={:.1} mib_s={:.2} slots={slots} delayed_peak={delayed_peak}",
            elapsed.as_secs_f64() * 1000.0,
            peak as f64 / 1024.0,
            bytes as f64 / 1048576.0 / elapsed.as_secs_f64()
        );
        cleanup_dir(&dir);
    }
}

/// Compare two repair plans for the same manifest. Only metadata is read.
#[test]
#[ignore = "manual repair profile: run with --ignored --nocapture --test-threads=1"]
fn profile_repair_plan() {
    use opencore_engine::{MrpackFile, MrpackIndex, MrpackLoader};
    use std::collections::HashSet;

    const FILES: usize = 2048;
    let dir = std::env::temp_dir().join(format!("absent-pack-{}", std::process::id()));
    assert!(!dir.exists());
    for run in 0..8 {
        for pass in 0..2 {
            let consume = (run + pass) % 2 == 0;
            let baseline = CURRENT.load(Ordering::SeqCst);
            PEAK.store(baseline, Ordering::SeqCst);
            let index = MrpackIndex {
                name: String::from("Repair"),
                version_id: String::from("test"),
                mc_version: String::from("1.21.8"),
                loader: MrpackLoader::Fabric {
                    version: String::from("0.16.10"),
                },
                dependencies: Default::default(),
                files: (0..FILES)
                    .map(|i| MrpackFile {
                        path: PathBuf::from(format!("mods/example-{i}.jar")),
                        sha1: "1".repeat(40),
                        sha512: Some("2".repeat(128)),
                        downloads: vec![format!(
                            "https://example.invalid/versions/{i}/example-{i}.jar"
                        )],
                        size: Some(4096),
                    })
                    .collect(),
            };
            let start = Instant::now();
            let requests = if consume {
                index.into_missing_requests(&dir)
            } else {
                let invalid: HashSet<_> = index
                    .verify_existing_files(&dir)
                    .unwrap()
                    .into_iter()
                    .collect();
                index
                    .files
                    .iter()
                    .filter(|file| invalid.contains(&file.path))
                    .map(|file| file.download_request(&dir))
                    .collect()
            };
            let elapsed = start.elapsed();
            let peak = PEAK.load(Ordering::SeqCst).saturating_sub(baseline);
            assert_eq!(requests.len(), FILES);
            assert!(requests[FILES - 1]
                .destination
                .ends_with("mods/example-2047.jar"));
            eprintln!(
                "[repair] run={run} consume={consume} elapsed_ms={:.3} peak_kib={:.1}",
                elapsed.as_secs_f64() * 1000.0,
                peak as f64 / 1024.0,
            );
        }
    }
}
