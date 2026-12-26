//! Disposable, cross-process launch hints. Never replace receipt verification,
//! persist a classpath, or store Java classes, user data or launch arguments.
use super::{mods, read_json, repair};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, BufReader, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_BYTES: u64 = 8 << 20;
const SCHEMA: u32 = 1;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct StartupStats {
    pub runtime_verified: usize,
    pub jars_reused: usize,
    pub jars_checked: usize,
    pub mods_reused: usize,
    pub mods_opened: usize,
    pub graph_reused: bool,
    pub published: bool,
}

#[derive(Clone, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub(super) struct Stamp {
    len: u64,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64, i64, i64),
    #[cfg(not(unix))]
    content: String,
}

pub(super) fn stamp(path: &Path) -> Option<Stamp> {
    let m = path.symlink_metadata().ok().filter(fs::Metadata::is_file)?;
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    Some(Stamp {
        len: m.len(),
        #[cfg(unix)]
        identity: (
            m.dev(),
            m.ino(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        ),
        #[cfg(not(unix))]
        content: opencore_mrpack::sha1_file_hex(path).ok()?,
    })
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Index {
    schema: u32,
    jars: BTreeMap<String, Stamp>,
    pub(super) mods: BTreeMap<String, mods::Entry>,
    pub(super) graph: Option<mods::Graph>,
}

pub(super) struct Startup<'a> {
    previous: Index,
    next: Index,
    pub(super) stats: &'a mut StartupStats,
}

impl<'a> Startup<'a> {
    pub(super) fn open(root: &Path, id: &str, stats: &'a mut StartupStats) -> Self {
        let key = format!("opencore/startup/{id}.json");
        let previous = repair::regular(root, &key)
            .ok()
            .filter(|f| f.len() <= MAX_BYTES)
            .and_then(|_| read_json::<Index>(&root.join(key), MAX_BYTES))
            .filter(|i| i.schema == SCHEMA && i.mods.len() <= 4096 && i.jars.len() <= 8192)
            .unwrap_or_default();
        Self {
            previous,
            next: Index {
                schema: SCHEMA,
                ..Index::default()
            },
            stats,
        }
    }

    // A receipt match has priority over ZIP inspection. Preserve an earlier
    // ZIP stamp as-is so the next warm-up still compares it with the file.
    // A repaired file must never inherit a newly minted stamp here.
    pub(super) fn retain_jar_hint(&mut self, key: &str) {
        if let Some(prior) = self.previous.jars.get(key) {
            self.next.jars.insert(key.to_owned(), prior.clone());
        }
    }

    pub(super) fn check_jar(&mut self, key: &str, path: &Path) -> bool {
        let Some(before) = stamp(path) else {
            return valid_zip(path);
        };
        let hit = self.previous.jars.get(key) == Some(&before);
        if hit {
            self.stats.jars_reused += 1;
        } else {
            self.stats.jars_checked += 1;
            if !valid_zip(path) {
                return false;
            }
        }
        if hit || stamp(path).as_ref() == Some(&before) {
            self.next.jars.insert(key.to_owned(), before);
        }
        true
    }

    pub(super) fn mods(&mut self) -> (&mut Index, &mut Index, &mut StartupStats) {
        (&mut self.previous, &mut self.next, self.stats)
    }

    pub(super) fn finish(self, root: &Path, id: &str) -> &'a mut StartupStats {
        if self.stats.graph_reused
            && self.stats.jars_checked == 0
            && self.previous.jars.len() == self.next.jars.len()
        {
            return self.stats;
        }
        if let Ok(data) = serde_json::to_vec(&self.next) {
            if data.len() as u64 <= MAX_BYTES {
                self.stats.published = publish(root, id, &data).is_ok();
            }
        }
        self.stats
    }
}

pub(super) fn valid_zip(path: &Path) -> bool {
    fs::File::open(path).is_ok_and(|f| zip::ZipArchive::new(BufReader::new(f)).is_ok())
}

// Different processes can finish simultaneously. Readers see a complete generation
// and always compare each file's current identity, even after an older writer wins.
fn publish(root: &Path, id: &str, data: &[u8]) -> io::Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let key = format!("opencore/startup/{id}.json");
    if !repair::safe_path(&key) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    repair::parent(root, &key, true)?;
    let dest = root.join(key);
    if dest.symlink_metadata().is_ok_and(|m| !m.is_file()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let temp = dest.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = out.write_all(data);
    drop(out);
    let result = result.and_then(|_| fs::rename(&temp, dest));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
