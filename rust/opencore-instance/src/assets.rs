//! Optional shared *data* objects. Game libraries, jars, saves and options are never redirected.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn regular(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > limit || meta.len() == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    fs::read(path)
}

fn directory(base: &Path, names: &[&str]) -> io::Result<PathBuf> {
    let mut dir = base.to_owned();
    for part in names {
        dir.push(part);
        if !fs::symlink_metadata(&dir)?.is_dir() {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(dir)
}

/// Return a pool only after the host has committed the last atomic directory move.
/// A local object tree takes precedence, including for existing installations and reinstalls.
/// The reference contains a single opaque hex key and cannot name a host path.
pub fn asset_pool(root: &Path, instance: &Path, index: &str) -> io::Result<Option<PathBuf>> {
    let reference = instance.join("asset-pool.id");
    match fs::symlink_metadata(&reference) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let local = directory(instance, &[".minecraft", "assets"])?;
    match fs::symlink_metadata(local.join("objects")) {
        Ok(m) if m.is_dir() => return Ok(None),
        Ok(_) => return Err(io::ErrorKind::InvalidInput.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let key = regular(&reference, 64)?;
    if key.len() != 64
        || !key.iter().all(u8::is_ascii_hexdigit)
        || index.is_empty()
        || index.len() > 120
        || !index
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let key = std::str::from_utf8(&key).map_err(|_| io::ErrorKind::InvalidData)?;
    let base = directory(root, &["opencore", "asset-pools", key])?;
    let assets = directory(&base, &[".minecraft", "assets"])?;
    directory(&assets, &["objects"])?;
    let filename = format!("{index}.json");
    let stored = directory(&assets, &["indexes"])?.join(&filename);
    let private = directory(&local, &["indexes"])?.join(&filename);
    if regular(&stored, 16 << 20)? != regular(&private, 16 << 20)? {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(base))
}
