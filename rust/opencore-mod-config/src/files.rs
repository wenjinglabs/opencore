//! All paths are anchored at a host-selected installation, never a server root.
use crate::{digest, Error, InstanceMetadata, Loaded, Result};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) const MAX_FILE: usize = 1024 * 1024;
pub(crate) const MAX_BATCH: usize = 16 * MAX_FILE;
const STATE: &str = ".opencore-config";
const DEPTH: usize = 6;

fn component(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 240
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.contains([':', '/', '\\', '\0'])
        && !name.chars().any(char::is_control)
}

pub(crate) fn validate_name(file: &str) -> Result<()> {
    if file.len() > 512
        || file.split('/').count() > DEPTH
        || !file.split('/').all(component)
        || !matches!(
            file.rsplit_once('.').map(|(_, ext)| ext),
            Some("json" | "json5" | "toml" | "properties")
        )
    {
        return Err(Error::Path);
    }
    Ok(())
}

fn exists(path: &Path, directory: bool) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(m) if (directory && m.is_dir()) || (!directory && m.is_file()) => Ok(true),
        Ok(_) => Err(Error::Path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn check_game(path: &Path) -> Result<()> {
    if !path.is_absolute() || !exists(path, true)? {
        return Err(Error::Path);
    }
    Ok(())
}

pub(crate) fn installation(root: &Path, id: &str) -> Result<(PathBuf, InstanceMetadata)> {
    if !component(id) || !root.is_absolute() {
        return Err(Error::Instance);
    }
    let instances = root.join("instances");
    let dir = instances.join(id);
    if !exists(&instances, true)? || !exists(&dir, true)? {
        return Err(Error::Instance);
    }
    let text = read_file(&dir.join("instance.json"))?.ok_or(Error::Instance)?;
    let meta: InstanceMetadata = serde_json::from_str(&text).map_err(|_| Error::Instance)?;
    if meta.id != id || meta.mc_version.is_empty() {
        return Err(Error::Instance);
    }
    Ok((dir, meta))
}

fn walk(
    dir: &Path,
    prefix: &str,
    files: &mut BTreeSet<String>,
    remaining: &mut usize,
) -> Result<()> {
    if !exists(dir, true)? {
        return Ok(());
    }
    for item in fs::read_dir(dir)? {
        *remaining = remaining.checked_sub(1).ok_or(Error::Limit)?;
        let entry = item?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !component(&name) {
            continue;
        }
        let rel = format!("{prefix}{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() && rel.split('/').count() < DEPTH {
            walk(&entry.path(), &format!("{rel}/"), files, remaining)?;
        } else if kind.is_file() && validate_name(&rel).is_ok() {
            files.insert(rel);
        }
    }
    Ok(())
}

pub(crate) fn list(game: &Path) -> Result<BTreeSet<String>> {
    let mut files = BTreeSet::new();
    let mut remaining = 8192;
    walk(&game.join("config"), "", &mut files, &mut remaining)?;
    Ok(files)
}

fn read_file(path: &Path) -> Result<Option<String>> {
    if !exists(path, false)? {
        return Ok(None);
    }
    let mut data = Vec::new();
    File::open(path)?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > MAX_FILE {
        return Err(Error::Limit);
    }
    Ok(Some(String::from_utf8(data).map_err(|_| Error::Format)?))
}

// Do not use create_dir_all through an existing symlink.
fn checked(base: &Path, relative: &str, create: bool) -> Result<PathBuf> {
    check_game(base)?;
    let (parents, _) = relative.rsplit_once('/').ok_or(Error::Path)?;
    let mut dir = base.to_owned();
    for part in parents.split('/') {
        dir.push(part);
        if !exists(&dir, true)? {
            if !create {
                break;
            }
            fs::create_dir(&dir)?;
        }
    }
    Ok(base.join(relative))
}

pub(crate) fn read_config(game: &Path, name: &str) -> Result<Option<String>> {
    validate_name(name)?;
    read_file(&checked(game, &format!("config/{name}"), false)?)
}

#[cfg(target_os = "android")]
type Lock = nix::fcntl::Flock<File>;
#[cfg(not(target_os = "android"))]
type Lock = File;

pub(crate) fn lock(instance: &Path) -> Result<Lock> {
    let path = checked(instance, &format!("{STATE}/write.lock"), true)?;
    exists(&path, false)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    // The Android std implementation reports Unsupported for File::try_lock.
    // The owned flock guard releases the advisory lock even on error paths.
    #[cfg(target_os = "android")]
    let lock =
        Lock::lock(lock, nix::fcntl::FlockArg::LockExclusiveNonblock).map_err(|(_, err)| {
            if err == nix::errno::Errno::EAGAIN {
                Error::Busy
            } else {
                Error::Io(err.into())
            }
        })?;
    #[cfg(not(target_os = "android"))]
    lock.try_lock().map_err(|e| match e {
        fs::TryLockError::WouldBlock => Error::Busy,
        fs::TryLockError::Error(e) => Error::Io(e),
    })?;
    Ok(lock)
}

pub(crate) fn history(
    instance: &Path,
    game: &Path,
    pack: &str,
) -> Result<(String, Option<String>)> {
    let id = digest(&format!("{}\0{pack}", game.canonicalize()?.display()));
    let name = format!("{STATE}/{id}.json");
    let original = read_file(&checked(instance, &name, false)?)?;
    Ok((name, original))
}

pub(crate) struct Write {
    base: PathBuf,
    relative: String,
    previous: Option<String>,
    next: String,
}

impl Write {
    pub(crate) fn config(game: &Path, loaded: &Loaded, next: String) -> Result<Self> {
        validate_name(&loaded.name)?;
        Ok(Self {
            base: game.to_owned(),
            relative: format!("config/{}", loaded.name),
            previous: (!loaded.from_template).then(|| loaded.text.clone()),
            next,
        })
    }
    pub(crate) fn state(
        instance: &Path,
        relative: String,
        previous: Option<String>,
        next: String,
    ) -> Self {
        Self {
            base: instance.to_owned(),
            relative,
            previous,
            next,
        }
    }
    fn destination(&self, create: bool) -> Result<PathBuf> {
        checked(&self.base, &self.relative, create)
    }
    fn check(&self, expected: Option<&str>) -> Result<PathBuf> {
        let path = self.destination(false)?;
        if read_file(&path)?.as_deref() != expected {
            return Err(Error::Changed);
        }
        Ok(path)
    }
}

struct Stage {
    dir: PathBuf,
    keep: bool,
}
impl Stage {
    fn prepare(write: &Write) -> Result<Self> {
        static SERIAL: AtomicU64 = AtomicU64::new(1);
        let dest = write.destination(true)?;
        let parent = dest.parent().ok_or(Error::Path)?;
        write.check(write.previous.as_deref())?;
        for _ in 0..32 {
            let dir = parent.join(format!(
                ".oc-config-{}-{}",
                std::process::id(),
                SERIAL.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
                Ok(()) => {}
            }
            let stage = Self { dir, keep: false };
            let save = |name: &str, text: &str| -> Result<()> {
                let mut f = File::create_new(stage.dir.join(name))?;
                f.write_all(text.as_bytes())?;
                if write.previous.is_some() {
                    let permissions = dest.symlink_metadata()?.permissions();
                    if permissions.readonly() {
                        return Err(io::Error::from(io::ErrorKind::PermissionDenied).into());
                    }
                    f.set_permissions(permissions)?;
                }
                f.sync_all()?;
                Ok(())
            };
            if let Some(previous) = &write.previous {
                save("original", previous)?;
            }
            save("next", &write.next)?;
            return Ok(stage);
        }
        Err(Error::Busy)
    }
    fn publish(&self, write: &Write) -> Result<()> {
        let dest = write.check(write.previous.as_deref())?;
        fs::rename(self.dir.join("next"), dest)?;
        Ok(())
    }
    fn revert(&mut self, write: &Write) -> Result<()> {
        self.keep = true;
        let dest = write.check(Some(&write.next))?;
        if write.previous.is_some() {
            fs::rename(self.dir.join("original"), dest)?;
        } else {
            fs::remove_file(dest)?;
        }
        self.keep = false;
        Ok(())
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(self.dir.join("next"));
            let _ = fs::remove_file(self.dir.join("original"));
            let _ = fs::remove_dir(&self.dir);
        }
    }
}

/// Verify and stage the complete batch first. Each publication is an atomic
/// rename. A later failure restores already published files in reverse order.
pub(crate) fn commit(writes: Vec<Write>) -> Result<()> {
    let mut stages = writes
        .iter()
        .map(Stage::prepare)
        .collect::<Result<Vec<_>>>()?;
    for (i, write) in writes.iter().enumerate() {
        if let Err(error) = stages[i].publish(write) {
            let mut incomplete = false;
            for j in (0..i).rev() {
                incomplete |= stages[j].revert(&writes[j]).is_err();
            }
            return Err(if incomplete { Error::Recovery } else { error });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_late_publish_error_rolls_back_prior_renames() {
        let base = std::env::temp_dir().join(format!("oc-rollback-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        fs::create_dir(base.join("config")).unwrap();
        let target = base.join("config/file.json");
        fs::write(&target, "old").unwrap();
        let change = |next: &str| Write {
            base: base.clone(),
            relative: "config/file.json".into(),
            previous: Some("old".into()),
            next: next.into(),
        };
        // Both stages see "old". Publishing the first invalidates the second.
        assert!(matches!(
            commit(vec![change("new"), change("collision")]),
            Err(Error::Changed)
        ));
        assert_eq!(fs::read_to_string(target).unwrap(), "old");
        assert_eq!(fs::read_dir(base.join("config")).unwrap().count(), 1);
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn instance_lock_is_released_on_drop() {
        let dir = std::env::temp_dir().join(format!("oc-lock-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let guard = lock(&dir).unwrap();
        assert!(matches!(lock(&dir), Err(Error::Busy)));
        drop(guard);
        drop(lock(&dir).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
}
