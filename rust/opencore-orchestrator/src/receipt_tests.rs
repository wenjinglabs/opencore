//! Public launch-preflight tests, entirely local managed receipt fixtures.
use super::*;

const OBJECTS: &str = ".minecraft/assets/objects/";
const INDEX: &str = ".minecraft/assets/indexes/5.json";

#[derive(Clone, Copy)]
struct Workload {
    assets: usize,
    asset_sizes: &'static [usize],
    libraries: usize,
    library_sizes: &'static [usize],
    client_size: usize,
}
const SMALL: Workload = Workload {
    assets: 8,
    asset_sizes: &[512, 2048, 8192],
    libraries: 2,
    library_sizes: &[64 << 10, 128 << 10],
    client_size: 1 << 20,
};
const THRESHOLD: Workload = Workload {
    assets: 60,
    asset_sizes: &[32, 256, 1024],
    libraries: 2,
    library_sizes: &[4096, 8192],
    client_size: 16 << 10,
};
// Dense tiny assets stress repeated read-buffer initialization without
// increasing bytes hashed to the size of a typical client JAR.
const TINY: Workload = Workload {
    assets: 3200,
    asset_sizes: &[32, 64, 128, 512],
    libraries: 2,
    library_sizes: &[4096, 8192],
    client_size: 64 << 10,
};
const METADATA: Workload = Workload {
    assets: 850,
    asset_sizes: &[256, 1024, 4096, 8192],
    libraries: 8,
    library_sizes: &[64 << 10, 128 << 10],
    client_size: 2 << 20,
};
const LARGE: Workload = Workload {
    assets: 1200,
    asset_sizes: &[4096, 8192, 32768, 131072],
    libraries: 24,
    library_sizes: &[256 << 10, 1 << 20, 2 << 20],
    client_size: 12 << 20,
};
const REGRESSION: Workload = Workload {
    assets: 300,
    asset_sizes: &[32, 256, 1024, 4096],
    libraries: 4,
    library_sizes: &[1024, 8192],
    client_size: 32 << 10,
};

fn payload(size: usize, seed: usize) -> Vec<u8> {
    let mut bytes = vec![(seed % 251 + 1) as u8; size];
    let identity = (seed as u64).to_le_bytes();
    bytes[..identity.len()].copy_from_slice(&identity);
    bytes[size - identity.len()..].copy_from_slice(&identity);
    bytes
}
fn stored_jar(size: usize, seed: usize) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(
        "payload",
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )
    .unwrap();
    zip.write_all(&payload(size, seed)).unwrap();
    zip.finish().unwrap().into_inner()
}
fn record_file(home: &Path, path: &str, content: &[u8]) -> Value {
    write_file(&home.join(path), content);
    opencore_download::set_readonly_0444(&home.join(path)).unwrap();
    json!({"path":path,"size":content.len(),"sha1":sha1_hex(content),"url":""})
}
struct Fixture {
    dir: TestDir,
    home: PathBuf,
    assets: Vec<String>,
    files: usize,
    bytes: u64,
}
impl Fixture {
    fn new(workload: Workload) -> Self {
        let dir = TestDir::new();
        let root = &dir.0;
        let home = root.join("instances").join(ID);
        java(root);
        fs::create_dir_all(home.join(".minecraft/mods")).unwrap();
        write_file(
            &home.join("instance.json"),
            json!({"id":ID,"mcVersion":"1.20.1"}).to_string(),
        );
        let mut classpath = vec![CLIENT.to_owned()];
        let mut files = vec![record_file(
            &home,
            CLIENT,
            &stored_jar(workload.client_size, 1),
        )];
        for i in 0..workload.libraries {
            let path = format!(".minecraft/libraries/test/lib{i:03}/1/lib{i:03}-1.jar");
            let size = workload.library_sizes[i % workload.library_sizes.len()];
            files.push(record_file(&home, &path, &stored_jar(size, i + 2)));
            classpath.push(path);
        }
        let mut assets = Vec::with_capacity(workload.assets);
        let mut index = serde_json::Map::new();
        for i in 0..workload.assets {
            let size = workload.asset_sizes[i % workload.asset_sizes.len()];
            let content = payload(size, i + 4096);
            let hash = sha1_hex(&content);
            let path = format!("{OBJECTS}{}/{hash}", &hash[..2]);
            index.insert(
                format!("fixture/data-{i:04}"),
                json!({"hash":hash,"size":size}),
            );
            files.push(record_file(&home, &path, &content));
            assets.push(path);
        }
        files.push(record_file(
            &home,
            INDEX,
            json!({"objects":index}).to_string().as_bytes(),
        ));
        let profile = json!({"mainClass":"fixture.Main","jvmArgs":[],"gameArgs":[],"assetsIndexName":"5","classpath":classpath,"javaMajor":17}).to_string();
        write_file(&home.join("launch-profile.json"), &profile);
        let bytes = files.iter().map(|f| f["size"].as_u64().unwrap()).sum();
        let count = files.len();
        write_file(
            &root.join(RECEIPT),
            json!({"profile":sha1_hex(profile.as_bytes()),"files":files}).to_string(),
        );
        Self {
            dir,
            home,
            assets,
            files: count,
            bytes,
        }
    }
    fn root(&self) -> &Path {
        &self.dir.0
    }
    fn to_shared_pool(&self) -> PathBuf {
        let key = "a".repeat(64);
        let pool = self.root().join("opencore/asset-pools").join(&key);
        write_file(&pool.join(INDEX), fs::read(self.home.join(INDEX)).unwrap());
        fs::rename(
            self.home.join(".minecraft/assets/objects"),
            pool.join(".minecraft/assets/objects"),
        )
        .unwrap();
        write_file(&self.home.join("asset-pool.id"), key);
        pool
    }
    async fn launch(&self, client: &Downloader) -> Vec<health::Issue> {
        let mut stats = health::StartupStats::default();
        health::inspect_launch(self.root(), ID, None, &[], client, &mut stats).await
    }
}
fn corrupt_same_length(path: &Path) -> Vec<u8> {
    let original = fs::read(path).unwrap();
    let mut changed = original.clone();
    let last = changed.len() - 1;
    changed[last] ^= 0x5a;
    write_file(path, &changed);
    original
}

#[tokio::test]
async fn large_managed_receipt_checks_shared_pool_and_exact_issue_order() {
    let fixture = Fixture::new(REGRESSION);
    let client = Downloader::with_default_config().unwrap();
    let pool = fixture.to_shared_pool();
    assert!(fixture.launch(&client).await.is_empty());
    let library = fixture.home.join(CLIENT);
    let original_jar = corrupt_same_length(&library);
    let missing = pool.join(&fixture.assets[2]);
    let original_missing = fs::read(&missing).unwrap();
    make_writable(&missing);
    fs::remove_file(&missing).unwrap();
    let changed = pool.join(&fixture.assets[270]);
    let before = fs::metadata(&changed).unwrap().modified().unwrap();
    let original_changed = corrupt_same_length(&changed);
    File::options()
        .write(true)
        .open(&changed)
        .unwrap()
        .set_modified(before)
        .unwrap();
    let expected = inspect(fixture.root(), ID, None, &[], None).await;
    assert_eq!(
        expected
            .iter()
            .map(|i| (i.level, i.code))
            .collect::<Vec<_>>(),
        [
            ("ERROR", "FILE_CORRUPT"),
            ("WARNING", "FILE_MISSING"),
            ("WARNING", "FILE_CORRUPT")
        ]
    );
    assert!(expected[0].detail.contains(CLIENT));
    assert!(expected[1].detail.contains(&fixture.assets[2]));
    assert!(expected[2].detail.contains(&fixture.assets[270]));
    for _ in 0..2 {
        assert_eq!(fixture.launch(&client).await, expected);
        assert!(!missing.exists());
        assert_ne!(fs::read(&changed).unwrap(), original_changed);
    }
    write_file(&library, original_jar);
    write_file(&missing, original_missing);
    write_file(&changed, original_changed);
    assert!(fixture.launch(&client).await.is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn large_managed_receipt_refuses_symlink_even_with_matching_bytes() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new(REGRESSION);
    let client = Downloader::with_default_config().unwrap();
    let path = fixture.home.join(&fixture.assets[10]);
    let content = fs::read(&path).unwrap();
    let outside = fixture.root().join("unmanaged");
    write_file(&outside, &content);
    make_writable(&path);
    fs::remove_file(&path).unwrap();
    symlink(&outside, &path).unwrap();
    let issues = fixture.launch(&client).await;
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(
        (issues[0].level, issues[0].code),
        ("WARNING", "UNSAFE_FILE")
    );
    assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
    assert_eq!(fs::read(outside).unwrap(), content);
}

#[tokio::test]
async fn duplicate_managed_receipt_paths_observe_earlier_repairs() {
    let fixture = Fixture::new(REGRESSION);
    let client = Downloader::with_default_config().unwrap();
    let path = fixture.home.join(CLIENT);
    let original = corrupt_same_length(&path);
    let changed = fs::read(&path).unwrap();
    let donor = fixture.root().join("instances/donor");
    write_file(&donor.join("instance.json"), "{}");
    write_file(&donor.join(CLIENT), &original);
    let mut receipt: Value =
        serde_json::from_slice(&fs::read(fixture.root().join(RECEIPT)).unwrap()).unwrap();
    let files = receipt["files"].as_array_mut().unwrap();
    let mut duplicate = files[0].clone();
    duplicate["sha1"] = json!(sha1_hex(&changed));
    // The second would appear good before the first repair, but is now bad.
    files.insert(16, duplicate);
    write_file(&fixture.root().join(RECEIPT), receipt.to_string());
    let issues = fixture.launch(&client).await;
    assert_eq!(
        issues.iter().map(|i| (i.level, i.code)).collect::<Vec<_>>(),
        [("ERROR", "FILE_CORRUPT"), ("REPAIRED", "FILE_REPAIRED")],
        "{issues:?}"
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(fs::read(donor.join(CLIENT)).unwrap(), original);
}

/// OPENCORE_RECEIPT_BENCH=small|threshold|tiny|metadata|large|damaged (default large).
#[tokio::test]
#[ignore = "performance measurement; run separately for each synthetic receipt"]
async fn managed_receipt_launch_benchmark() {
    use std::time::Instant;
    const REPS: usize = 12;
    let name = std::env::var("OPENCORE_RECEIPT_BENCH").unwrap_or_else(|_| "large".to_owned());
    let workload = match name.as_str() {
        "small" => SMALL,
        "threshold" => THRESHOLD,
        "tiny" => TINY,
        "metadata" => METADATA,
        "large" | "damaged" => LARGE,
        _ => panic!("unknown receipt workload: {name}"),
    };
    let fixture = Fixture::new(workload);
    let client = Downloader::with_default_config().unwrap();
    // Corrupt the first receipt entry, exercising stale precheck invalidation
    // even when the remaining batch would otherwise be healthy.
    let changed = fixture.home.join(CLIENT);
    let original = (name == "damaged").then(|| corrupt_same_length(&changed));
    let expected = if original.is_some() {
        vec![("ERROR", "FILE_CORRUPT")]
    } else {
        Vec::new()
    };
    let verify = |found: Vec<health::Issue>| {
        assert_eq!(
            found.iter().map(|i| (i.level, i.code)).collect::<Vec<_>>(),
            expected,
            "{found:?}"
        );
    };
    // First verifier invocation has no startup index; writes during setup
    // may populate page cache. This is not a cold physical disk benchmark.
    let start = Instant::now();
    verify(fixture.launch(&client).await);
    let first = start.elapsed().as_secs_f64() * 1000.0;
    for _ in 0..3 {
        verify(fixture.launch(&client).await);
    }
    let mut samples = Vec::with_capacity(REPS);
    for _ in 0..REPS {
        let start = Instant::now();
        let issues = fixture.launch(&client).await;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        verify(issues);
    }
    if let Some(original) = original {
        assert_ne!(fs::read(&changed).unwrap(), original);
        write_file(&changed, original);
        assert!(fixture.launch(&client).await.is_empty());
    }
    samples.sort_by(f64::total_cmp);
    let median = (samples[REPS / 2 - 1] + samples[REPS / 2]) / 2.0;
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("RECEIPT_BENCH name={name} files={} bytes={} cpus={cpus} reps={REPS} first_ms={first:.3} median_ms={median:.3} p90_ms={:.3} min_ms={:.3} max_ms={:.3}",fixture.files,fixture.bytes,samples[(REPS*9).div_ceil(10)-1],samples[0],samples[REPS-1]);
}
