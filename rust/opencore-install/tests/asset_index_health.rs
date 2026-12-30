//! Public launch-health behavior, including historically receipt-verified skip.
use opencore_install::health;
use opencore_mrpack::sha1_file_hex;
use serde_json::json;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use zip::write::SimpleFileOptions;

const ID: &str = "1.20.1";
const INDEX: &str = ".minecraft/assets/indexes/5.json";
const CLIENT: &str = ".minecraft/versions/1.20.1/1.20.1.jar";
const LIMIT: usize = 16 << 20;
static NEXT: AtomicU64 = AtomicU64::new(0);

fn write(path: &Path, data: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

struct Fixture {
    root: PathBuf,
    home: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "opencore-asset-health-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let home = root.join("instances").join(ID);
        write(
            &home.join("instance.json"),
            r#"{"id":"1.20.1","mcVersion":"1.20.1"}"#,
        );
        write(
            &home.join("launch-profile.json"),
            json!({"mainClass":"test.Main","jvmArgs":[],"gameArgs":[],"classpath":[CLIENT],"assetsIndexName":"5","javaMajor":17}).to_string(),
        );
        let mut jar = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        jar.start_file("fixture", SimpleFileOptions::default())
            .unwrap();
        jar.write_all(b"fixture jar").unwrap();
        write(&home.join(CLIENT), jar.finish().unwrap().into_inner());
        write(&root.join("runtime/extracted/jre-17/bin/java"), b"test");
        write(
            &root.join("runtime/extracted/jre-17/lib/server/libjvm.so"),
            b"test",
        );
        fs::create_dir_all(home.join(".minecraft/mods")).unwrap();
        Self { root, home }
    }

    fn index(&self, bytes: impl AsRef<[u8]>) {
        write(&self.home.join(INDEX), bytes);
    }

    async fn issues(&self) -> Vec<health::Issue> {
        health::inspect(&self.root, ID, None, &[], None).await
    }

    async fn expect_valid(&self, valid: bool) {
        let issues = self.issues().await;
        if valid {
            assert!(issues.is_empty(), "{issues:?}");
        } else {
            assert_eq!(issues.len(), 1, "{issues:?}");
            assert_eq!(
                (issues[0].level, issues[0].code),
                ("ERROR", "ASSET_INDEX_INVALID")
            );
            assert_eq!(issues[0].detail, INDEX);
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[tokio::test]
async fn unreceipted_asset_index_checks_exact_schema_and_16_mib_limit() {
    let f = Fixture::new();
    for bytes in [
        r#"{}"#.as_bytes(),
        r#"{"objects":{"minecraft/textures/fixture":{"hash":"fixture","size":5}}}"#.as_bytes(),
        br#"{"objects":{"a":["x",1],"a":{"hash":"y","size":4}}}"#.as_slice(),
    ] {
        f.index(bytes);
        f.expect_valid(true).await;
        // Prewarm uses same path but does not expose issues; subsequent check
        // must still observe current contents, not a persistent verdict.
        let _ = health::prewarm(&f.root, ID).await;
        f.expect_valid(true).await;
    }
    for bytes in [
        b"".as_slice(),
        br#"{"objects":{"a":{"hash":"x"}}}"#.as_slice(),
        br#"{"objects":{"a":{"hash":"x","size":1},"b":{"hash":"x","size":-1}}}"#.as_slice(),
        br#"{"objects":{}} extra"#.as_slice(),
        b"{\"objects\":{\"a\":{\"hash\":\"\xff\",\"size\":1}}}".as_slice(),
    ] {
        f.index(bytes);
        f.expect_valid(false).await;
    }
    let mut exact = b"{\"objects\":{}}".to_vec();
    exact.resize(LIMIT, b' ');
    f.index(&exact);
    f.expect_valid(true).await;
    exact.push(b' ');
    f.index(exact);
    f.expect_valid(false).await;
    fs::remove_file(f.home.join(INDEX)).unwrap();
    f.expect_valid(false).await;
}

#[cfg(unix)]
#[tokio::test]
async fn fallback_asset_index_does_not_follow_symlinks() {
    let f = Fixture::new();
    let donor = f.root.join("external.json");
    write(&donor, b"{}");
    fs::create_dir_all(f.home.join(INDEX).parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&donor, f.home.join(INDEX)).unwrap();
    f.expect_valid(false).await;
}

#[tokio::test]
async fn receipt_verifies_hash_before_existing_parse_skip() {
    let f = Fixture::new();
    let bad = b"{\"objects\":null}";
    f.index(bad);
    f.expect_valid(false).await;
    // A receipt whose exact bytes are verified historically suppresses
    // fallback structural validation. Preserve that boundary; do not expand it.
    let receipt = f.root.join("opencore/repair").join(format!("{ID}.json"));
    write(
        &receipt,
        json!({
            "profile":sha1_file_hex(&f.home.join("launch-profile.json")).unwrap(),
            "files":[{
                "path":INDEX,"size":bad.len(),
                "sha1":sha1_file_hex(&f.home.join(INDEX)).unwrap(),
                "url":""
            }]
        })
        .to_string(),
    );
    f.expect_valid(true).await;
    let mut changed = bad.to_vec();
    changed[0] = b'!';
    f.index(&changed);
    let issues = f.issues().await;
    // Receipt management reports the hash failure and marks the entry
    // checked even if damaged. Do not duplicate that issue via fallback.
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!((issues[0].level, issues[0].code), ("ERROR", "FILE_CORRUPT"));
    assert_eq!(fs::read(f.home.join(INDEX)).unwrap(), changed);
    fs::remove_file(receipt).unwrap();
    f.expect_valid(false).await;
}
