use opencore_instance::asset_pool;
use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const LIMIT: usize = 16 * 1024 * 1024;
const INDEX: &str = ".minecraft/assets/indexes/5.json";

struct Fixture {
    root: PathBuf,
    instance: PathBuf,
    pool: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "oc-asset-index-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let key = "b".repeat(64);
        let instance = root.join("instances/one");
        let pool = root.join("opencore/asset-pools").join(&key);
        fs::create_dir_all(instance.join(".minecraft/assets/indexes")).unwrap();
        fs::create_dir_all(pool.join(".minecraft/assets/indexes")).unwrap();
        fs::create_dir_all(pool.join(".minecraft/assets/objects")).unwrap();
        fs::write(instance.join("asset-pool.id"), key).unwrap();
        Self {
            root,
            instance,
            pool,
        }
    }

    fn set_equal(&self, size: usize) {
        write_pattern(&self.instance.join(INDEX), size);
        write_pattern(&self.pool.join(INDEX), size);
    }

    fn resolve(&self) -> std::io::Result<Option<PathBuf>> {
        asset_pool(&self.root, &self.instance, "5")
    }

    fn assert_equal(&self) {
        assert_eq!(self.resolve().unwrap(), Some(self.pool.clone()));
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write_pattern(path: &Path, size: usize) {
    let pattern = [b'a'; 4096];
    let mut out = File::create(path).unwrap();
    let mut remaining = size;
    while remaining != 0 {
        let len = remaining.min(pattern.len());
        out.write_all(&pattern[..len]).unwrap();
        remaining -= len;
    }
}

fn write_byte(path: &Path, offset: usize, value: u8) {
    let mut file = File::options().write(true).open(path).unwrap();
    file.seek(SeekFrom::Start(offset as u64)).unwrap();
    file.write_all(&[value]).unwrap();
}

#[test]
fn streams_exactly_equal_at_chunk_and_manifest_limits() {
    let f = Fixture::new();
    // Equality compares raw bytes rather than parsed/transformed JSON.
    for size in [1, 2, 65535, 65536, 65537, 1 << 20, 4 << 20, LIMIT] {
        f.set_equal(size);
        f.assert_equal();
    }
}

#[test]
fn rejects_unequal_lengths_and_same_length_differences_anywhere() {
    let f = Fixture::new();
    let size = 2 * 65536 + 7;
    f.set_equal(size);
    let shared = f.pool.join(INDEX);
    for offset in [0, 65535, 65536, size / 2, size - 1] {
        write_byte(&shared, offset, b'b');
        assert!(f.resolve().is_err(), "difference at byte {offset}");
        write_byte(&shared, offset, b'a');
        f.assert_equal();
    }
    // Truncated shared file, and then extra bytes on the private side.
    File::options()
        .write(true)
        .open(&shared)
        .unwrap()
        .set_len((size - 1) as u64)
        .unwrap();
    assert!(f.resolve().is_err());
    f.set_equal(size);
    File::options()
        .write(true)
        .open(f.instance.join(INDEX))
        .unwrap()
        .set_len((size + 1) as u64)
        .unwrap();
    assert!(f.resolve().is_err());
}

#[test]
fn rejects_empty_and_oversized_indexes_on_either_side() {
    let f = Fixture::new();
    for size in [0, LIMIT + 1] {
        f.set_equal(1);
        File::create(f.instance.join(INDEX))
            .unwrap()
            .set_len(size as u64)
            .unwrap();
        assert!(f.resolve().is_err());

        f.set_equal(1);
        File::create(f.pool.join(INDEX))
            .unwrap()
            .set_len(size as u64)
            .unwrap();
        assert!(f.resolve().is_err());

        File::create(f.instance.join(INDEX))
            .unwrap()
            .set_len(size as u64)
            .unwrap();
        assert!(f.resolve().is_err());
    }
}

#[test]
fn validates_marker_and_index_name_and_keeps_local_tree_precedence() {
    let f = Fixture::new();
    f.set_equal(2);
    f.assert_equal();
    let marker = f.instance.join("asset-pool.id");
    for bad in [
        String::new(),
        "b".repeat(63),
        "b".repeat(65),
        "g".repeat(64),
        format!("{}\n", "b".repeat(64)),
        "../other".to_owned(),
    ] {
        fs::write(&marker, bad).unwrap();
        assert!(f.resolve().is_err());
    }
    fs::write(&marker, "b".repeat(64)).unwrap();
    for bad in ["", ".", "..", "../5", "a/b", "a\\b", "5\n"] {
        assert!(asset_pool(&f.root, &f.instance, bad).is_err());
    }
    assert!(asset_pool(&f.root, &f.instance, &"a".repeat(121)).is_err());
    // Existing private object tree always takes precedence; even a stale
    // marker/index must not redirect the game to the shared object tree.
    fs::create_dir_all(f.instance.join(".minecraft/assets/objects")).unwrap();
    fs::write(&marker, "../invalid").unwrap();
    fs::write(f.pool.join(INDEX), b"different").unwrap();
    assert_eq!(f.resolve().unwrap(), None);
    fs::remove_file(marker).unwrap();
    assert_eq!(f.resolve().unwrap(), None);
}

#[test]
fn rejects_nonregular_and_missing_index_inputs() {
    let f = Fixture::new();
    f.set_equal(10);
    let private = f.instance.join(INDEX);
    fs::remove_file(&private).unwrap();
    assert!(f.resolve().is_err());
    fs::create_dir(&private).unwrap();
    assert!(f.resolve().is_err());
}

#[cfg(unix)]
#[test]
fn rejects_symlink_marker_indexes_and_parents() {
    use std::os::unix::fs::symlink;
    for location in ["marker", "private", "shared", "parent", "local_objects"] {
        let f = Fixture::new();
        f.set_equal(2);
        match location {
            "marker" => {
                let target = f.root.join("marker-copy");
                fs::write(&target, "b".repeat(64)).unwrap();
                let marker = f.instance.join("asset-pool.id");
                fs::remove_file(&marker).unwrap();
                symlink(target, marker).unwrap();
            }
            "private" => {
                let private = f.instance.join(INDEX);
                fs::remove_file(&private).unwrap();
                symlink(f.pool.join(INDEX), private).unwrap();
            }
            "shared" => {
                let shared = f.pool.join(INDEX);
                fs::remove_file(&shared).unwrap();
                symlink(f.instance.join(INDEX), shared).unwrap();
            }
            "parent" => {
                let parent = f.pool.join(".minecraft/assets/indexes");
                let outside = f.root.join("other-indexes");
                fs::rename(&parent, &outside).unwrap();
                symlink(outside, parent).unwrap();
            }
            "local_objects" => {
                symlink(
                    f.pool.join(".minecraft/assets/objects"),
                    f.instance.join(".minecraft/assets/objects"),
                )
                .unwrap();
            }
            _ => unreachable!(),
        }
        assert!(f.resolve().is_err(), "accepted symlink {location}");
    }
}
