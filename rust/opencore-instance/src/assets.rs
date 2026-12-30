//! Optional shared *data* objects. Game libraries, jars, saves and options are never redirected.
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const MAX_INDEX_BYTES: u64 = 16 << 20;
const INDEX_CHUNK_BYTES: usize = 64 * 1024;

fn open_regular(path: &Path, limit: u64) -> io::Result<(File, u64)> {
    let meta = fs::symlink_metadata(path)?;
    let len = meta.len();
    if !meta.is_file() || len > limit || len == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let file = File::open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || opened.len() != len {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Recheck the opened object rather than using a path-based size for
    // an unbounded read. On Unix also reject a different inode.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.dev() != meta.dev() || opened.ino() != meta.ino() {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok((file, len))
}

// Probe exactly one byte past the validated length. An index/marker that
// grew after the metadata check must not be accepted as an equal prefix,
// and a changed file must never cause an unbounded allocation or read.
fn expect_eof(reader: &mut impl Read) -> io::Result<()> {
    let mut extra = [0; 1];
    loop {
        match reader.read(&mut extra) {
            Ok(0) => return Ok(()),
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

fn unchanged_length(file: &File, len: u64) -> io::Result<()> {
    if file.metadata()?.len() != len {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn compare_exact(left: &mut impl Read, right: &mut impl Read, len: u64) -> io::Result<()> {
    if len == 0 || len > MAX_INDEX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Large indexes need at most two 64 KiB buffers, not two complete
    // copies. Small files still allocate only their validated length.
    let chunk = len.min(INDEX_CHUNK_BYTES as u64) as usize;
    let mut a = vec![0; chunk];
    let mut b = vec![0; chunk];
    let mut remaining = len;
    while remaining > 0 {
        let count = remaining.min(chunk as u64) as usize;
        left.read_exact(&mut a[..count])?;
        right.read_exact(&mut b[..count])?;
        if a[..count] != b[..count] {
            return Err(io::ErrorKind::InvalidData.into());
        }
        remaining -= count as u64;
    }
    expect_eof(left)?;
    expect_eof(right)
}

fn equal_indexes(stored: &Path, private: &Path) -> io::Result<()> {
    let (mut a, len) = open_regular(stored, MAX_INDEX_BYTES)?;
    let (mut b, private_len) = open_regular(private, MAX_INDEX_BYTES)?;
    if len != private_len {
        return Err(io::ErrorKind::InvalidData.into());
    }
    compare_exact(&mut a, &mut b, len)?;
    unchanged_length(&a, len)?;
    unchanged_length(&b, len)
}

fn pool_key(path: &Path) -> io::Result<[u8; 64]> {
    let (mut file, len) = open_regular(path, 64)?;
    if len != 64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut key = [0; 64];
    file.read_exact(&mut key)?;
    expect_eof(&mut file)?;
    unchanged_length(&file, len)?;
    Ok(key)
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
    let key = pool_key(&reference)?;
    if !key.iter().all(u8::is_ascii_hexdigit)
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
    equal_indexes(&stored, &private)?;
    Ok(Some(base))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Choppy<'a> {
        bytes: &'a [u8],
        width: usize,
        interrupt: bool,
        tail_error: Option<io::ErrorKind>,
    }

    impl Read for Choppy<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.interrupt {
                self.interrupt = false;
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.bytes.is_empty() {
                return match self.tail_error {
                    Some(kind) => Err(kind.into()),
                    None => Ok(0),
                };
            }
            let count = self.bytes.len().min(self.width).min(buf.len());
            buf[..count].copy_from_slice(&self.bytes[..count]);
            self.bytes = &self.bytes[count..];
            self.interrupt = true;
            Ok(count)
        }
    }

    #[test]
    fn exact_comparison_handles_unequal_short_reads_and_retries_interrupts() {
        let bytes = vec![0x5a; INDEX_CHUNK_BYTES + 3];
        let mut a = Choppy {
            bytes: &bytes,
            width: 17,
            interrupt: true,
            tail_error: None,
        };
        let mut b = Choppy {
            bytes: &bytes,
            width: 103,
            interrupt: false,
            tail_error: None,
        };
        compare_exact(&mut a, &mut b, bytes.len() as u64).unwrap();
    }

    #[test]
    fn exact_comparison_rejects_truncation_growth_and_io_errors() {
        for (mut a, mut b, len, kind) in [
            (
                b"abc".as_slice(),
                b"ab".as_slice(),
                3,
                io::ErrorKind::UnexpectedEof,
            ),
            (
                b"ab".as_slice(),
                b"ab".as_slice(),
                3,
                io::ErrorKind::UnexpectedEof,
            ),
            (
                b"abcd".as_slice(),
                b"abcd".as_slice(),
                3,
                io::ErrorKind::InvalidData,
            ),
            (
                b"abc".as_slice(),
                b"abcd".as_slice(),
                3,
                io::ErrorKind::InvalidData,
            ),
            (
                b"abc".as_slice(),
                b"abd".as_slice(),
                3,
                io::ErrorKind::InvalidData,
            ),
        ] {
            assert_eq!(compare_exact(&mut a, &mut b, len).unwrap_err().kind(), kind);
        }
        for len in [0, MAX_INDEX_BYTES + 1] {
            assert_eq!(
                compare_exact(&mut b"abc".as_slice(), &mut b"abc".as_slice(), len)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::InvalidData
            );
        }
        // A terminal error at the expected EOF is not a successful match.
        let mut bad = Choppy {
            bytes: b"abc",
            width: 2,
            interrupt: true,
            tail_error: Some(io::ErrorKind::PermissionDenied),
        };
        assert_eq!(
            compare_exact(&mut b"abc".as_slice(), &mut bad, 3)
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
    }
}
