//! Local instance metadata scanning (`<root>/instances/<id>/instance.json`).

mod assets;
pub use assets::asset_pool;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum InstanceError {
    #[error("invalid instance id: {0}")]
    InvalidId(String),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceMetadata {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub mc_version: String,
    #[serde(default)]
    pub loader: Option<String>,
    #[serde(default)]
    pub loader_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSummary {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub directory: String,
}

impl From<(InstanceMetadata, String)> for InstanceSummary {
    fn from((metadata, directory): (InstanceMetadata, String)) -> Self {
        Self {
            id: metadata.id.clone(),
            name: if metadata.name.is_empty() {
                metadata.id
            } else {
                metadata.name
            },
            mc_version: metadata.mc_version,
            loader: metadata.loader,
            loader_version: metadata.loader_version,
            directory,
        }
    }
}

/// Best-effort, deterministic scanner for isolated instance directories.
#[derive(Debug, Clone)]
pub struct InstanceScanner {
    root: PathBuf,
}

impl InstanceScanner {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }

    /// Scans all instances sorted by id, skipping directories without a valid manifest.
    pub fn scan(&self) -> Result<Vec<InstanceSummary>, io::Error> {
        let entries = match fs::read_dir(self.instances_dir()) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err),
        };
        let mut instances = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let manifest = path.join("instance.json");
            let Ok(bytes) = fs::read(&manifest) else {
                continue;
            };
            let Ok(metadata) = serde_json::from_slice::<InstanceMetadata>(&bytes) else {
                continue;
            };
            if metadata.id.is_empty() || metadata.mc_version.is_empty() {
                continue;
            }
            instances.push(InstanceSummary::from((
                metadata,
                path.to_string_lossy().into_owned(),
            )));
        }
        instances.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(instances)
    }

    /// Best-effort scanning of all `.jar` files under an instance directory's
    /// `.minecraft/libraries` and `.minecraft/versions` folders, sorted for a
    /// deterministic classpath.
    pub fn scan_instance_jars(&self, instance_dir: &str) -> Vec<String> {
        let minecraft = PathBuf::from(instance_dir).join(".minecraft");
        let mut jars = Vec::new();
        for root in [minecraft.join("libraries"), minecraft.join("versions")] {
            collect_jars(&root, &mut jars);
        }
        jars.sort();
        jars.into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    pub fn load(&self, id: &str) -> Result<Option<InstanceMetadata>, InstanceError> {
        if id.is_empty()
            || id == "."
            || id == ".."
            || id.contains('/')
            || id.contains('\\')
            || id.contains(':')
        {
            return Err(InstanceError::InvalidId(id.to_string()));
        }
        let manifest = self.instances_dir().join(id).join("instance.json");
        match fs::read(&manifest) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }
}

fn collect_jars(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jars(&path, out);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
            let root = std::env::temp_dir().join(format!(
                "opencore-instance-test-{}-{id}",
                std::process::id()
            ));
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn scans_sorted_valid_instances_and_skips_junk() {
        let dir = TestDir::new();
        let root = dir.0.join("runtime");
        let instances = root.join("instances");
        for (folder, json) in [
            (
                "1.20.1-fabric",
                r#"{"id":"1.20.1-fabric","name":"Fabric","mcVersion":"1.20.1","loader":"fabric","loaderVersion":"0.16.10"}"#,
            ),
            (
                "1.20.1-forge",
                r#"{"id":"1.20.1-forge","mcVersion":"1.20.1","loader":"forge","loaderVersion":"47.3.0"}"#,
            ),
            ("broken", "{not json"),
            ("missing-version", r#"{"id":"bad","mcVersion":""}"#),
        ] {
            let path = instances.join(folder);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("instance.json"), json).unwrap();
        }
        fs::create_dir_all(instances.join("empty-dir")).unwrap();
        fs::write(instances.join("stray-file.txt"), "ignore me").unwrap();

        let scanner = InstanceScanner::new(&root);
        let found = scanner.scan().unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "1.20.1-fabric");
        assert_eq!(found[0].name, "Fabric");
        assert_eq!(found[0].loader.as_deref(), Some("fabric"));
        assert_eq!(found[1].id, "1.20.1-forge");
        assert_eq!(found[1].name, "1.20.1-forge");
        assert_eq!(found[1].loader.as_deref(), Some("forge"));

        let loaded = scanner.load("1.20.1-forge").unwrap().unwrap();
        assert_eq!(loaded.loader_version.as_deref(), Some("47.3.0"));
        assert!(scanner.load("missing").unwrap().is_none());
        assert!(matches!(
            scanner.load("../escape"),
            Err(InstanceError::InvalidId(_))
        ));
    }

    #[test]
    fn asset_pool_is_scoped_and_requires_an_exact_index() {
        let fixture = TestDir::new();
        let root = &fixture.0;
        let instance = root.join("instances/one");
        let id = "b".repeat(64);
        let shared = root.join("opencore/asset-pools").join(&id);
        for dir in [&instance, &shared] {
            fs::create_dir_all(dir.join(".minecraft/assets/indexes")).unwrap();
            fs::write(dir.join(".minecraft/assets/indexes/5.json"), "{}").unwrap();
        }
        fs::create_dir_all(shared.join(".minecraft/assets/objects")).unwrap();
        assert_eq!(asset_pool(root, &instance, "5").unwrap(), None);
        let marker = instance.join("asset-pool.id");
        fs::write(&marker, &id).unwrap();
        assert_eq!(
            asset_pool(root, &instance, "5").unwrap(),
            Some(shared.clone())
        );
        assert!(asset_pool(root, &instance, "../escape").is_err());
        fs::write(shared.join(".minecraft/assets/indexes/5.json"), "bad").unwrap();
        assert!(asset_pool(root, &instance, "5").is_err());
        fs::write(&marker, "../unrelated").unwrap();
        assert!(asset_pool(root, &instance, "5").is_err());
        fs::create_dir_all(instance.join(".minecraft/assets/objects")).unwrap();
        assert_eq!(asset_pool(root, &instance, "5").unwrap(), None);
    }

    #[test]
    fn scan_missing_root_returns_empty() {
        let dir = TestDir::new();
        let scanner = InstanceScanner::new(dir.0.join("missing"));
        assert!(scanner.scan().unwrap().is_empty());
    }

    #[test]
    fn scans_instance_jars_sorted() {
        let dir = TestDir::new();
        let root = dir.0.join("runtime");
        let instance = root.join("instances/1.20.1");
        fs::create_dir_all(instance.join(".minecraft/libraries/org/ow2/asm/9.7")).unwrap();
        fs::create_dir_all(instance.join(".minecraft/versions/1.20.1")).unwrap();
        fs::write(
            instance.join(".minecraft/libraries/org/ow2/asm/9.7/asm-9.7.jar"),
            "j",
        )
        .unwrap();
        fs::write(instance.join(".minecraft/libraries/not-a-jar.txt"), "x").unwrap();
        fs::write(instance.join(".minecraft/versions/1.20.1/1.20.1.jar"), "j").unwrap();
        let scanner = InstanceScanner::new(&root);
        let jars = scanner.scan_instance_jars(instance.to_str().unwrap());
        assert_eq!(jars.len(), 2);
        assert!(jars[0].ends_with("asm-9.7.jar"));
        assert!(jars[1].ends_with("1.20.1.jar"));
        assert!(jars[0] < jars[1]);
    }
}
