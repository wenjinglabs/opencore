//! Restart-safe identity for direct resources whose host supplies no digest.
//! The sidecar contains only a URL fingerprint, length and strong entity tag.
use super::{io_failure, ranges, remove_file_if_exists, SourceFailureKind};
use reqwest::header::HeaderValue;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(super) struct Validator {
    path: PathBuf,
    fingerprint: [u8; 32],
    pub prior: Option<(u64, HeaderValue)>,
}

impl Validator {
    pub async fn load(part: &Path, url: &str, length: u64) -> Self {
        let path = part.with_extension("part.etag");
        let fingerprint = Sha256::digest(url.as_bytes()).into();
        let mut validator = Self {
            path,
            fingerprint,
            prior: None,
        };
        if length > 0
            && tokio::fs::metadata(&validator.path)
                .await
                .is_ok_and(|m| m.len() <= 1064)
        {
            if let Ok(data) = tokio::fs::read(&validator.path).await {
                validator.prior = validator.decode(&data, length);
            }
        }
        validator
    }

    fn decode(&self, data: &[u8], length: u64) -> Option<(u64, HeaderValue)> {
        if data.get(..32)? != self.fingerprint {
            return None;
        }
        let size = u64::from_le_bytes(data.get(32..40)?.try_into().ok()?);
        let tag = HeaderValue::from_bytes(data.get(40..)?).ok()?;
        (length < size && ranges::is_strong(&tag)).then_some((size, tag))
    }

    // Called after truncation and before the first write. Cancellation at
    // any point leaves either an empty file or the correct validator.
    pub async fn begin(
        &self,
        size: Option<u64>,
        tag: Option<&HeaderValue>,
    ) -> Result<(), SourceFailureKind> {
        remove_file_if_exists(&self.path)
            .await
            .map_err(io_failure)?;
        if let (Some(size), Some(tag)) = (size, tag.filter(|t| t.as_bytes().len() <= 1024)) {
            let mut data = self.fingerprint.to_vec();
            data.extend_from_slice(&size.to_le_bytes());
            data.extend_from_slice(tag.as_bytes());
            let mut file = tokio::fs::File::create_new(&self.path)
                .await
                .map_err(io_failure)?;
            use tokio::io::AsyncWriteExt;
            file.write_all(&data).await.map_err(io_failure)?;
            file.flush().await.map_err(io_failure)?;
        }
        Ok(())
    }

    pub fn clear(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
