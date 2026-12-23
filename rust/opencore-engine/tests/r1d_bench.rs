//! R1d benchmarks: streaming download heap peak (< 32 MB) and cold instance scan (< 50 ms).

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use opencore_engine::{DownloadRequest, Downloader, DownloaderConfig, InstanceScanner};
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

struct StreamingServer {
    addr: std::net::SocketAddr,
    task: tokio::task::JoinHandle<()>,
}

impl StreamingServer {
    async fn start(file_count: usize, file_size: u64) -> Self {
        static CHUNK: [u8; 64 * 1024] = [0x5a; 64 * 1024];
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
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
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {file_size}\r\nConnection: close\r\n\r\n"
                    );
                    if socket.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }
                    let mut remaining = file_size;
                    while remaining > 0 {
                        let n = remaining.min(CHUNK.len() as u64) as usize;
                        if socket.write_all(&CHUNK[..n]).await.is_err() {
                            return;
                        }
                        remaining -= n as u64;
                    }
                    let _ = socket.flush().await;
                });
            }
        });
        Self { addr, task }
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
