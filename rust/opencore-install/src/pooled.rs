//! Reuse an existing, explicitly shared, content-addressed asset set on fresh installs.
use super::*;
use std::io::{self, Write};

const OBJECTS: &str = ".minecraft/assets/objects/";

/// Overrides can intentionally replace even indexed content. Give these packs a private tree.
pub(super) fn allowed(archive: &Path, index: &MrpackIndex) -> io::Result<bool> {
    if index.files.iter().any(|f| f.path.starts_with("assets")) {
        return Ok(false);
    }
    let zip = ZipArchive::new(File::open(archive)?).map_err(io::Error::other)?;
    for file in zip.file_names() {
        let path = file.map_err(io::Error::other)?.replace('\\', "/");
        let mut components = Path::new(&path).iter();
        if components
            .next()
            .is_some_and(|part| part == "overrides" || part == "client-overrides")
            && components.next().is_some_and(|part| part == "assets")
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn matches_file(pool: &Path, spec: &PlannedFile, immutable: bool) -> bool {
    let (Some(hash), Some(size)) = (&spec.sha1, spec.size) else {
        return false;
    };
    if hash.len() != 40
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
        || (immutable && spec.path != format!("{OBJECTS}{}/{hash}", &hash[..2]))
    {
        return false;
    }
    let Ok(meta) = health::regular(pool, &spec.path) else {
        return false;
    };
    meta.len() == size
        && (!immutable || meta.permissions().readonly())
        && sha1_file_hex(&pool.join(&spec.path))
            .is_ok_and(|digest| digest.eq_ignore_ascii_case(hash))
}

pub(super) struct Shared {
    key: String,
    index: String,
}

impl Shared {
    pub(super) fn find(
        root: &Path,
        instance: &Path,
        siblings: &[PathBuf],
        index: &str,
        files: &[PlannedFile],
    ) -> Option<Self> {
        // Never remove or repurpose a player's existing local directory.
        let assets = instance.join(".minecraft/assets");
        if fs::symlink_metadata(&assets).is_ok()
            || fs::symlink_metadata(instance.join("asset-pool.id")).is_ok()
            || !fs::symlink_metadata(instance.join(".minecraft")).is_ok_and(|m| m.is_dir())
        {
            return None;
        }
        let name = format!(".minecraft/assets/indexes/{index}.json");
        let manifest = files.iter().find(|f| f.path == name)?;
        if files.iter().any(|f| {
            f.path.starts_with(".minecraft/assets/")
                && f.path != name
                && !f.path.starts_with(OBJECTS)
        }) {
            return None;
        }
        let mut seen = HashSet::new();
        for other in siblings {
            let Ok(Some(pool)) = opencore_instance::asset_pool(root, other, index) else {
                continue;
            };
            if !seen.insert(pool.clone()) || !matches_file(&pool, manifest, false) {
                continue;
            }
            let mut objects = files
                .iter()
                .filter(|f| f.path.starts_with(OBJECTS))
                .peekable();
            if objects.peek().is_some() && objects.all(|f| matches_file(&pool, f, true)) {
                return Some(Self {
                    key: pool.file_name()?.to_str()?.to_owned(),
                    index: index.into(),
                });
            }
        }
        None
    }

    pub(super) fn covers(&self, file: &PlannedFile) -> bool {
        file.path.starts_with(OBJECTS)
    }

    pub(super) fn commit(self, root: &Path, instance: &Path) -> io::Result<()> {
        let path = instance.join("asset-pool.id");
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let result = out
            .write_all(self.key.as_bytes())
            .and_then(|_| out.sync_all())
            .and_then(|_| {
                if opencore_instance::asset_pool(root, instance, &self.index)?.is_some() {
                    Ok(())
                } else {
                    Err(io::ErrorKind::InvalidData.into())
                }
            });
        drop(out);
        if result.is_err() {
            let _ = fs::remove_file(path);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_installs_require_verified_read_only_objects_and_exact_manifest() {
        let temp = std::env::temp_dir().join(format!(
            "oc-pooled-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let pool = temp.join("opencore/asset-pools").join("e".repeat(64));
        let peer = temp.join("instances/one");
        let target = temp.join("instances/two");
        let name = ".minecraft/assets/indexes/12.json";
        for dir in [&peer, &pool] {
            fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
            fs::write(dir.join(name), "{}").unwrap();
        }
        fs::create_dir_all(target.join(".minecraft")).unwrap();
        fs::write(peer.join("asset-pool.id"), "e".repeat(64)).unwrap();
        let hash = sha1_file_hex(&pool.join(name)).unwrap();
        let path = format!("{OBJECTS}{}/{hash}", &hash[..2]);
        let object = pool.join(&path);
        fs::create_dir_all(object.parent().unwrap()).unwrap();
        fs::write(&object, "{}").unwrap();
        let spec = |path: String| PlannedFile {
            path,
            url: String::new(),
            size: Some(2),
            sha1: Some(hash.clone()),
        };
        let files = [spec(name.into()), spec(path)];
        let find = || Shared::find(&temp, &target, std::slice::from_ref(&peer), "12", &files);
        assert!(find().is_none());
        let old = fs::metadata(&object).unwrap().permissions();
        let mut perms = old.clone();
        perms.set_readonly(true);
        fs::set_permissions(&object, perms).unwrap();
        let shared = find().unwrap();
        assert!(shared.covers(&files[1]));
        assert!(!shared.covers(&files[0]));
        fs::write(peer.join(name), "[]").unwrap();
        assert!(find().is_none());
        fs::write(peer.join(name), "{}").unwrap();
        fs::create_dir_all(target.join(name).parent().unwrap()).unwrap();
        fs::write(target.join(name), "{}").unwrap();
        assert!(find().is_none());
        shared.commit(&temp, &target).unwrap();
        assert_eq!(
            opencore_instance::asset_pool(&temp, &target, "12").unwrap(),
            Some(pool)
        );
        fs::set_permissions(object, old).unwrap();
        fs::remove_dir_all(temp).unwrap();
    }
}
