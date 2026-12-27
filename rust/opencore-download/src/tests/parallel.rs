use super::*;

const CHUNK: usize = 1024 * 1024;
const SIZE: usize = CHUNK * 10 + 73;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Behavior {
    #[default]
    Normal,
    SlowFirst,
    BlockTail,
    DropOnce,
    BusyOnce,
    RetryAfter,
    BadEnd,
    Changed,
    WeakTag,
    Untagged,
    Corrupt,
    IgnoreLater,
}

pub(super) async fn respond(
    socket: &mut TcpStream,
    shared: &MockShared,
    headers: &HashMap<String, String>,
    route: &MockRoute,
    range: &str,
) -> std::io::Result<()> {
    use Behavior::*;
    let (start, end) = range
        .strip_prefix("bytes=")
        .unwrap()
        .split_once('-')
        .unwrap();
    let start = start.parse::<usize>().unwrap();
    let total = route.body.len();
    if start >= total {
        return write_status_only(socket, 416).await;
    }
    let end = end.parse::<usize>().unwrap().min(total - 1);
    let mode = route.bounded;
    if headers.get("accept-encoding").map(String::as_str) != Some("identity") {
        return write_status_only(socket, 400).await;
    }
    if headers.get("if-range").map(String::as_str) == Some("\"one\"") {
        shared.conditional.fetch_add(1, Ordering::SeqCst);
    }
    let later = start >= CHUNK;
    if start == CHUNK && mode == RetryAfter {
        return socket.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
    }
    if start == CHUNK
        && mode == BusyOnce
        && shared.dropped_once.lock().unwrap().insert(range.into())
    {
        return write_status_only(socket, 503).await;
    }
    if later && mode == IgnoreLater {
        return write_status_only(socket, 200).await;
    }
    let tag = match mode {
        Untagged => "",
        WeakTag => "ETag: W/\"weak\"\r\n",
        Changed if later => "ETag: \"two\"\r\n",
        _ => "ETag: \"one\"\r\n",
    };
    let last = if later && mode == BadEnd {
        end - 1
    } else {
        end
    };
    let head = format!(
        "HTTP/1.1 206 Partial Content\r\n{tag}Content-Length: {}\r\nContent-Range: bytes {start}-{last}/{total}\r\nConnection: close\r\n\r\n",
        end - start + 1
    );
    socket.write_all(head.as_bytes()).await?;
    if later && mode == BlockTail {
        // Wait until cancellation closes the socket.
        let _ = socket.read(&mut [0; 1]).await;
        return Ok(());
    }
    if mode == SlowFirst {
        tokio::time::sleep(Duration::from_millis(if later { 25 } else { 80 })).await;
    }
    if mode == DropOnce
        && start == 2 * CHUNK
        && shared.dropped_once.lock().unwrap().insert(range.into())
    {
        return socket.write_all(&route.body[start..start + 999]).await;
    }
    if later && mode == Corrupt {
        socket.write_all(&[route.body[start] ^ 1]).await?;
        return socket.write_all(&route.body[start + 1..=end]).await;
    }
    socket.write_all(&route.body[start..=end]).await
}

fn data() -> Vec<u8> {
    let mut body = vec![0; SIZE];
    for (i, block) in body.chunks_mut(65521).enumerate() {
        block.fill(i as u8);
    }
    body
}

fn route(mode: Behavior) -> MockRoute {
    MockRoute {
        bounded: mode,
        ..MockRoute::ok(data())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn out_of_order_ranges_resume_once_and_hash_in_order() {
    let server = MockServer::start().await;
    let route = route(Behavior::SlowFirst);
    let bytes = route.body.clone();
    server.route("/full", route);
    let dir = TestDir::new();
    let dest = dir.path("full");
    let offset = 32771;
    std::fs::write(part_path(&dest), &bytes[..offset]).unwrap();
    let count = Arc::new(AtomicU64::new(0));
    let downloader = Downloader::with_default_config()
        .unwrap()
        .with_byte_counter(count.clone());
    let request = DownloadRequest::new(&dest, [server.url("/full")])
        .with_expected_size(SIZE as u64)
        .with_sha256(sha256_hex(&bytes));
    let progress = DownloadProgress::default();
    let result = downloader
        .download_limited(request, SIZE as u64, &progress)
        .await
        .unwrap();
    assert_eq!(result.resumed_from, offset as u64);
    assert_eq!(count.load(Ordering::Relaxed), (SIZE - offset) as u64);
    let (done, total, lanes) = progress.snapshot();
    assert_eq!((done, total), (SIZE as u64, SIZE as u64));
    assert!((1..=4).contains(&lanes));
    assert!(server.max_active() >= 2 && server.max_active() <= 4);
    let mut actual = server.range_headers();
    let mut expected = (offset..SIZE)
        .step_by(CHUNK)
        .map(|i| format!("bytes={i}-{}", (i + CHUNK).min(SIZE) - 1))
        .collect::<Vec<_>>();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected);
    assert_eq!(
        server.shared.conditional.load(Ordering::SeqCst),
        expected.len() - 1
    );
    assert_eq!(std::fs::read(&dest).unwrap(), *bytes);
    assert!(is_readonly(&dest));
    assert!(!part_path(&dest).exists());
}

#[tokio::test]
async fn transient_pressure_shrinks_the_window_and_retries_only_one_slice() {
    let server = MockServer::start().await;
    let dir = TestDir::new();
    let dest = dir.path("busy");
    server.route("/busy", route(Behavior::BusyOnce));
    let progress = DownloadProgress::default();
    let downloader = Downloader::with_default_config().unwrap();
    let request = DownloadRequest::new(&dest, [server.url("/busy")])
        .with_sha256(sha256_hex(&data()))
        .with_expected_size(SIZE as u64);
    let done = downloader
        .download_limited(request, SIZE as u64, &progress)
        .await
        .unwrap();
    assert_eq!(done.bytes, SIZE as u64);
    // The four-window hold consumes the remaining full slices at one lane.
    assert_eq!(progress.snapshot(), (SIZE as u64, SIZE as u64, 1));
    assert_eq!(
        server
            .range_headers()
            .iter()
            .filter(|v| *v == "bytes=1048576-2097151")
            .count(),
        2
    );
    assert_eq!(server.range_headers().len(), SIZE.div_ceil(CHUNK) + 1);
    assert_eq!(
        downloader.slots.available_permits(),
        DEFAULT_MAX_CONCURRENCY
    );
}

#[tokio::test]
async fn explicit_retry_after_does_not_trigger_an_immediate_retry_or_full_get() {
    let server = MockServer::start().await;
    let dir = TestDir::new();
    let dest = dir.path("backoff");
    server.route("/backoff", route(Behavior::RetryAfter));
    let downloader = Downloader::with_default_config().unwrap();
    let request =
        DownloadRequest::new(&dest, [server.url("/backoff")]).with_expected_size(SIZE as u64);
    let err = downloader.download(request).await.unwrap_err();
    assert!(matches!(err, DownloadError::AllSourcesFailed { failures }
        if matches!(failures[0].kind, SourceFailureKind::Http { status: 429 })));
    let ranges = server.range_headers();
    assert_eq!(
        ranges
            .iter()
            .filter(|v| *v == "bytes=1048576-2097151")
            .count(),
        1
    );
    assert_eq!(
        server.shared.request_paths.lock().unwrap().len(),
        ranges.len()
    );
    assert!(!dest.exists());
    assert_eq!(
        downloader.slots.available_permits(),
        DEFAULT_MAX_CONCURRENCY
    );
}

#[tokio::test]
async fn retry_only_the_interrupted_slice() {
    let server = MockServer::start().await;
    let dir = TestDir::new();
    server.route("/retry", route(Behavior::DropOnce));
    let dest = dir.path("retry");
    let downloader = Downloader::with_default_config()
        .unwrap()
        .for_resources()
        .unwrap();
    let result = downloader
        .download(DownloadRequest::new(&dest, [server.url("/retry")]))
        .await
        .unwrap();
    assert_eq!(result.bytes, SIZE as u64);
    let ranges = server.range_headers();
    assert_eq!(ranges.len(), SIZE.div_ceil(2 * CHUNK) + 1);
    assert_eq!(
        ranges
            .iter()
            .filter(|r| *r == "bytes=2097152-4194303")
            .count(),
        2
    );
    assert_eq!(std::fs::read(&dest).unwrap(), data());
    assert!(!is_readonly(&dest));
}

#[tokio::test]
async fn malformed_or_changed_ranges_restart_without_combining_versions() {
    for mode in [
        Behavior::BadEnd,
        Behavior::Changed,
        Behavior::IgnoreLater,
        Behavior::WeakTag,
        Behavior::Untagged,
    ] {
        let server = MockServer::start().await;
        server.route("/update", route(mode));
        let dir = TestDir::new();
        let dest = dir.path("update");
        let downloader = Downloader::with_default_config()
            .unwrap()
            .for_resources()
            .unwrap();
        let progress = DownloadProgress::default();
        let request = DownloadRequest::new(&dest, [server.url("/update")]);
        downloader
            .download_limited(request, SIZE as u64, &progress)
            .await
            .unwrap();
        let count = server.range_headers().len();
        assert_eq!(server.shared.request_paths.lock().unwrap().len(), count + 1);
        if matches!(mode, Behavior::WeakTag | Behavior::Untagged) {
            assert_eq!(count, 1);
        } else {
            assert!(count >= 2);
        }
        assert_eq!(progress.snapshot(), (SIZE as u64, SIZE as u64, 1));
        assert_eq!(std::fs::read(dest).unwrap(), data());
    }
}

#[tokio::test]
async fn checksum_failure_never_replaces_existing_destination() {
    let server = MockServer::start().await;
    let dir = TestDir::new();
    let dest = dir.path("old");
    std::fs::write(&dest, b"prior version").unwrap();
    server.route("/bad", route(Behavior::Corrupt));
    let request = DownloadRequest::new(&dest, [server.url("/bad")])
        .with_expected_size(SIZE as u64)
        .with_sha1(sha1_hex(&data()));
    let result = Downloader::with_default_config()
        .unwrap()
        .download(request)
        .await;
    assert!(
        matches!(result,Err(DownloadError::AllSourcesFailed{failures})
        if matches!(failures[0].kind,SourceFailureKind::ChecksumMismatch{ .. }))
    );
    assert_eq!(std::fs::read(&dest).unwrap(), b"prior version");
    assert!(!part_path(&dest).exists());
}

#[tokio::test]
async fn cancellation_retains_only_completed_prefix_for_untagged_digest_resume() {
    let server = MockServer::start().await;
    let dir = TestDir::new();
    let dest = dir.path("pause");
    server.route("/pause", route(Behavior::BlockTail));
    let downloader = Downloader::with_default_config()
        .unwrap()
        .for_resources()
        .unwrap();
    let request = DownloadRequest::new(&dest, [server.url("/pause")])
        .with_expected_size(SIZE as u64)
        .with_sha256(sha256_hex(&data()));
    let progress = DownloadProgress::default();
    {
        let active = downloader.download_limited(request.clone(), SIZE as u64, &progress);
        tokio::pin!(active);
        tokio::select! {
            _ = &mut active => panic!("server should still be waiting"),
            _ = tokio::time::sleep(Duration::from_secs(10)) => panic!("no prefix"),
            _ = async {while progress.snapshot().0 == 0 {tokio::time::sleep(Duration::from_millis(5)).await;}} => {}
        }
    }
    assert!(!dest.exists());
    assert_eq!(std::fs::read(part_path(&dest)).unwrap(), &data()[..CHUNK]);
    server.route("/pause", route(Behavior::Untagged));
    let done = downloader.download(request).await.unwrap();
    assert_eq!(done.resumed_from, CHUNK as u64);
    assert_eq!(std::fs::read(&dest).unwrap(), data());
    assert_eq!(
        downloader.slots.available_permits(),
        DEFAULT_MAX_CONCURRENCY
    );
}

#[tokio::test]
async fn direct_restart_pins_validator_and_rejects_replaced_content() {
    for changed in [false, true] {
        let server = MockServer::start().await;
        let dir = TestDir::new();
        let dest = dir.path("market");
        let meta = part_path(&dest).with_extension("part.etag");
        let client = || {
            Downloader::with_default_config()
                .unwrap()
                .for_resources()
                .unwrap()
        };
        let request = DownloadRequest::new(&dest, [server.url("/archive")]);
        server.route("/archive", route(Behavior::BlockTail));
        let progress = DownloadProgress::default();
        {
            let first = client();
            let active = first.download_limited(request.clone(), SIZE as u64, &progress);
            tokio::pin!(active);
            tokio::select! {
                _ = &mut active => panic!("tail should still be waiting"),
                _ = tokio::time::sleep(Duration::from_secs(10)) => panic!("no prefix"),
                _ = async {while progress.snapshot().0 == 0 {tokio::time::sleep(Duration::from_millis(5)).await;}} => {}
            }
        }
        assert_eq!(
            std::fs::metadata(part_path(&dest)).unwrap().len(),
            2 * CHUNK as u64
        );
        assert!(meta.is_file());
        assert!(
            validator::Validator::load(&part_path(&dest), &server.url("/other"), 1)
                .await
                .prior
                .is_none()
        );
        let mut body = data();
        if changed {
            body.fill(42);
        }
        server.route(
            "/archive",
            MockRoute {
                bounded: if changed {
                    Behavior::Changed
                } else {
                    Behavior::Normal
                },
                ..MockRoute::ok(body.clone())
            },
        );
        let before = server.shared.conditional.load(Ordering::SeqCst);
        let done = client().download(request).await.unwrap();
        assert!(server.shared.conditional.load(Ordering::SeqCst) > before);
        assert_eq!(
            done.resumed_from,
            if changed { 0 } else { 2 * CHUNK as u64 }
        );
        assert_eq!(std::fs::read(dest).unwrap(), body);
        assert!(!meta.exists());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn resource_and_core_clients_share_the_same_bounded_slots() {
    let server = MockServer::start().await;
    let dir = TestDir::new();
    let source = route(Behavior::SlowFirst);
    server.route("/files", source);
    let core = Downloader::new(DownloaderConfig {
        max_concurrency: 3,
        ..Default::default()
    })
    .unwrap();
    let host = core.for_resources().unwrap();
    let request = |name| {
        DownloadRequest::new(dir.path(name), [server.url("/files")]).with_expected_size(SIZE as u64)
    };
    let work = async { tokio::join!(core.download(request("a")), host.download(request("b"))) };
    let (a, b) = tokio::time::timeout(Duration::from_secs(10), work)
        .await
        .unwrap();
    assert_eq!(a.unwrap().bytes, SIZE as u64);
    assert_eq!(b.unwrap().bytes, SIZE as u64);
    assert!(server.max_active() <= 3);
    assert_eq!(core.slots.available_permits(), 3);
    assert_eq!(host.slots.available_permits(), 3);
    assert!(is_readonly(&dir.path("a")));
    assert!(!is_readonly(&dir.path("b")));
}

#[tokio::test]
async fn ignores_range_without_a_second_get_and_honors_one_slot() {
    for slots in [1, 4] {
        let server = MockServer::start().await;
        server.route("/whole", route(Behavior::Normal).ignoring_range());
        let dir = TestDir::new();
        let dest = dir.path("file");
        let client = Downloader::new(DownloaderConfig {
            max_concurrency: slots,
            ..Default::default()
        })
        .unwrap();
        let request =
            DownloadRequest::new(&dest, [server.url("/whole")]).with_expected_size(SIZE as u64);
        let progress = DownloadProgress::default();
        client
            .download_limited(request, SIZE as u64, &progress)
            .await
            .unwrap();
        assert_eq!(server.range_headers().len(), usize::from(slots > 1));
        assert_eq!(server.shared.request_paths.lock().unwrap().len(), 1);
        assert_eq!(progress.snapshot(), (SIZE as u64, SIZE as u64, 1));
        assert_eq!(std::fs::read(dest).unwrap(), data());
    }
}

#[tokio::test]
async fn direct_client_enforces_limits_and_ignores_unauthenticated_old_bytes() {
    let server = MockServer::start().await;
    let dir = TestDir::new();
    let dest = dir.path("resource");
    let host = Downloader::with_default_config()
        .unwrap()
        .for_resources()
        .unwrap();
    let progress = DownloadProgress::default();
    server.route("/large", route(Behavior::Normal));
    server.route("/small", MockRoute::ok(b"final".to_vec()));
    server.route(
        "/stream",
        MockRoute {
            chunked: true,
            ..MockRoute::ok(vec![0; 4096]).drop_first_after(2048)
        },
    );
    server.route("/empty", MockRoute::ok(vec![]));
    for (path, limit) in [
        ("/large", 8192),
        ("/large", 8 * 1024 * 1024),
        ("/stream", 512),
        ("/empty", 1024),
    ] {
        let result = host
            .download_limited(
                DownloadRequest::new(&dest, [server.url(path)]),
                limit,
                &progress,
            )
            .await;
        assert!(result.is_err());
        assert!(!dest.exists());
        assert!(std::fs::metadata(part_path(&dest)).map_or(0, |m| m.len()) <= limit);
    }
    std::fs::write(part_path(&dest), b"old").unwrap();
    let request = DownloadRequest::new(&dest, [server.url("/small")]);
    let done = host
        .download_limited(request, SIZE as u64, &progress)
        .await
        .unwrap();
    assert_eq!(done.resumed_from, 0);
    assert_eq!(std::fs::read(dest).unwrap(), b"final");
    assert_eq!(server.shared.request_paths.lock().unwrap().len(), 5);
}

#[tokio::test]
async fn single_unknown_size_uses_probe_and_digest() {
    let dir = TestDir::new();
    let server = MockServer::start().await;
    server.route("/unsized", route(Behavior::Untagged));
    let dest = dir.path("unsized");
    let downloader = Downloader::with_default_config().unwrap();
    let request =
        DownloadRequest::new(&dest, [server.url("/unsized")]).with_sha256(sha256_hex(&data()));
    downloader.download(request).await.unwrap();
    assert_eq!(server.range_headers().len(), SIZE.div_ceil(2 * CHUNK));
    assert_eq!(std::fs::read(dest).unwrap(), data());
}

#[tokio::test]
async fn finish_cached_complete_file_or_repair_damaged_prefix_once() {
    let dir = TestDir::new();
    let server = MockServer::start().await;
    let body = b"verified contents";
    server.route("/cached", MockRoute::ok(body.to_vec()));
    let dest = dir.path("file");
    let downloader = Downloader::with_default_config().unwrap();
    let request = DownloadRequest::new(&dest, [server.url("/cached")])
        .with_expected_size(body.len() as u64)
        .with_sha256(sha256_hex(body));
    std::fs::write(part_path(&dest), body).unwrap();
    let done = downloader.download(request.clone()).await.unwrap();
    assert_eq!(done.resumed_from, body.len() as u64);
    assert!(server.shared.request_paths.lock().unwrap().is_empty());
    std::fs::write(part_path(&dest), b"broken").unwrap();
    let done = downloader.download(request).await.unwrap();
    assert_eq!(done.resumed_from, 0);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    assert_eq!(server.range_headers(), ["bytes=6-"]);
    assert_eq!(server.shared.request_paths.lock().unwrap().len(), 2);
}
