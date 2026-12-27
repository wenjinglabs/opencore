//! Bounded parallel GETs. Only the coordinator can write to the part file.
//! In-flight plus out-of-order chunks never exceed the reserved lane count.
use super::{
    adaptive::{Feedback, Window},
    hash_existing_part, io_failure, transport, DownloadRequest, Downloader, SourceFailureKind,
    StreamingHasher, Transfer,
};
use reqwest::header::{
    HeaderValue, ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_RANGE, ETAG, IF_RANGE, RANGE,
    RETRY_AFTER,
};
use reqwest::{Response, StatusCode};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tokio::task::JoinSet;

const MIN_SIZE: u64 = 8 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
const SMALL_FILE: u64 = 32 * MIB;

pub(super) enum Outcome {
    Single(Option<Response>),
    Finished(u64),
    Restart,
}

/// Verify the inclusive end (including a short final slice), total, identity
/// encoding and declared length. An open-ended resume must reach EOF.
pub(super) fn validate(
    response: &Response,
    start: u64,
    end: u64,
    expected: Option<u64>,
) -> Option<u64> {
    let headers = response.headers();
    if headers
        .get(CONTENT_ENCODING)
        .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
    {
        return None;
    }
    let raw = headers
        .get(CONTENT_RANGE)?
        .to_str()
        .ok()?
        .strip_prefix("bytes ")?;
    let (span, total) = raw.split_once('/')?;
    let (first, last) = span.split_once('-')?;
    let (first, last, total) = (
        first.parse::<u64>().ok()?,
        last.parse::<u64>().ok()?,
        total.parse::<u64>().ok()?,
    );
    if first != start
        || start >= total
        || last != end.min(total - 1)
        || expected.is_some_and(|size| size != total)
        || response
            .content_length()
            .is_some_and(|length| length != last - start + 1)
    {
        return None;
    }
    Some(total)
}

pub(super) fn strong_etag(response: &Response) -> Option<HeaderValue> {
    response
        .headers()
        .get(ETAG)
        .filter(|v| is_strong(v))
        .cloned()
}

pub(super) fn is_strong(value: &HeaderValue) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 2
        && bytes.first() == Some(&b'"')
        && bytes.last() == Some(&b'"')
        && bytes[1..bytes.len() - 1]
            .iter()
            .all(|b| *b == 0x21 || (0x23..=0x7e).contains(b) || *b >= 0x80)
}

fn get(
    client: &reqwest::Client,
    url: &str,
    start: u64,
    end: u64,
    tag: Option<&HeaderValue>,
) -> reqwest::RequestBuilder {
    let builder = client
        .get(url)
        .header(ACCEPT_ENCODING, "identity")
        .header(RANGE, format!("bytes={start}-{end}"));
    match tag {
        Some(value) => builder.header(IF_RANGE, value),
        None => builder,
    }
}

pub(super) async fn try_parallel(
    downloader: &Downloader,
    url: &str,
    request: &DownloadRequest,
    part: &Path,
    offset: u64,
    hasher: &mut StreamingHasher,
    transfer: &Transfer<'_>,
) -> Result<Outcome, SourceFailureKind> {
    // Frequent checkpoints on medium files, fewer round trips on big archives.
    let chunk = if request.expected_size.is_some_and(|size| size <= SMALL_FILE) {
        MIB
    } else {
        2 * MIB
    };
    let prior = transfer.prior(offset);
    let eligible = match request.expected_size.or_else(|| prior.map(|p| p.0)) {
        Some(size) => size >= MIN_SIZE && size.saturating_sub(offset) > chunk,
        None => transfer.probe_unknown && transfer.limit >= MIN_SIZE && offset == 0,
    };
    if !eligible {
        return Ok(Outcome::Single(None));
    }
    // Reserve the second slot before probing. Two files racing for one
    // spare slot must not both open a bounded request and discard one.
    let Ok(second) = downloader.slots.try_acquire() else {
        return Ok(Outcome::Single(None));
    };

    // Probe using the first real data request. Never download a second copy
    // when the server ignores Range and returns the full representation.
    let end = offset.saturating_add(chunk - 1);
    let probe = get(&downloader.client, url, offset, end, prior.map(|p| &p.1))
        .send()
        .await
        .map_err(transport)?;
    match probe.status() {
        StatusCode::OK => return Ok(Outcome::Single(Some(probe))),
        StatusCode::PARTIAL_CONTENT => (),
        StatusCode::RANGE_NOT_SATISFIABLE
        | StatusCode::BAD_REQUEST
        | StatusCode::FORBIDDEN
        | StatusCode::NOT_IMPLEMENTED => return Ok(Outcome::Restart),
        status => {
            return Err(SourceFailureKind::Http {
                status: status.as_u16(),
            })
        }
    }
    let Some(total) = validate(&probe, offset, end, request.expected_size) else {
        return Ok(Outcome::Restart);
    };
    if total > transfer.limit {
        return Err(super::too_large());
    }
    if offset == 0 && total <= chunk {
        // A bounded GET for a previously unknown small file returned all of it.
        return Ok(Outcome::Single(Some(probe)));
    }
    let tag = strong_etag(&probe);
    let has_digest = request.expected_sha1.is_some()
        || request.expected_sha256.is_some()
        || request.expected_sha512.is_some();
    if !has_digest
        && (tag.is_none()
            || (offset != 0
                && prior.is_none_or(|(size, old)| total != *size || tag.as_ref() != Some(old))))
        || total < MIN_SIZE
    {
        return Ok(Outcome::Restart);
    }

    transfer.start(offset, Some(total), 2)?;
    let source = Arc::new(Source {
        feedback: Feedback::default(),
        client: downloader.client.clone(),
        url: url.to_owned(),
        total,
        tag,
    });
    let mut jobs = JoinSet::new();
    let mut pending = BTreeMap::<u64, Vec<u8>>::new();
    let mut first = Some(probe);
    let (mut next, mut written) = (offset, offset);
    let file = tokio::fs::OpenOptions::new()
        .create(offset == 0)
        .truncate(offset == 0)
        .append(offset != 0)
        .write(true)
        .open(part)
        .await
        .map_err(io_failure)?;
    if offset != 0 {
        hash_existing_part(part, offset, hasher).await?;
    } else if let Some(entity) = transfer.validator {
        entity.begin(Some(total), source.tag.as_ref()).await?;
    }
    let mut writer = Writer {
        file: file.into_std().await,
        hash: std::mem::take(hasher),
    };
    let mut spare = None;
    // Exclude the initial TLS handshake and prefix verification from speed measurements.
    let mut window = Window::new(
        &downloader.slots,
        second,
        &source.feedback,
        downloader.request_budget(),
    );
    while written < total {
        window.release_idle(jobs.len() + pending.len());
        while next < total && jobs.len() + pending.len() < window.lanes() {
            let worker = source.clone();
            let start = next;
            next = next.saturating_add(chunk).min(total);
            let stop = next - 1;
            let response = first.take();
            let buffer = spare
                .take()
                .unwrap_or_else(|| Vec::with_capacity((next - start) as usize));
            let epoch = window.dispatched();
            jobs.spawn(async move {
                (
                    start,
                    epoch,
                    worker.read(start, stop, response, buffer).await,
                )
            });
        }
        if let Some(data) = pending.remove(&written) {
            let len = data.len() as u64;
            written += len;
            let last = written == total;
            let (next_writer, buffer) =
                tokio::task::spawn_blocking(move || writer.append(data, last))
                    .await
                    .map_err(|err| SourceFailureKind::LocalIo(err.to_string()))?
                    .map_err(io_failure)?;
            writer = next_writer;
            if next < total {
                spare = Some(buffer);
            }
            transfer.written(len);
            continue;
        }
        let (start, epoch, result) = jobs
            .join_next()
            .await
            .expect("next slice is scheduled")
            .map_err(|e| SourceFailureKind::Transport(e.to_string()))?;
        let data = match result {
            Ok(data) => data,
            Err(SourceFailureKind::Protocol(_)) => {
                jobs.shutdown().await;
                return Ok(Outcome::Restart);
            }
            Err(error) => return Err(error),
        };
        let lanes = window.lanes();
        window.complete(epoch, (total - next).div_ceil(chunk));
        if window.lanes() != lanes {
            transfer.lanes(window.lanes());
        }
        pending.insert(start, data);
    }
    *hasher = writer.hash;
    Ok(Outcome::Finished(written))
}

// Move one owned buffer through a single writer, then recycle it for the
// next request. No file copies, unordered disk writes or per-slice fsyncs.
struct Writer {
    file: std::fs::File,
    hash: StreamingHasher,
}

impl Writer {
    fn append(mut self, mut data: Vec<u8>, last: bool) -> std::io::Result<(Self, Vec<u8>)> {
        self.file.write_all(&data)?;
        self.hash.update(&data);
        if last {
            self.file.sync_all()?;
        }
        data.clear();
        Ok((self, data))
    }
}

struct Source {
    feedback: Feedback,
    client: reqwest::Client,
    url: String,
    total: u64,
    tag: Option<HeaderValue>,
}

impl Source {
    async fn read(
        &self,
        start: u64,
        end: u64,
        response: Option<Response>,
        mut buffer: Vec<u8>,
    ) -> Result<Vec<u8>, SourceFailureKind> {
        // Retry only this slice. Honor explicit server backoff by surfacing
        // the failure instead of guessing when to hit that origin again.
        let mut first = response;
        for retried in [false, true] {
            let response = match first.take() {
                Some(probe) => Ok(probe),
                None => get(&self.client, &self.url, start, end, self.tag.as_ref())
                    .send()
                    .await
                    .map_err(transport),
            };
            let result = match response {
                Ok(r) if matches!(r.status().as_u16(), 408 | 429 | 500..=599) => {
                    if retried || r.headers().contains_key(RETRY_AFTER) {
                        return Err(SourceFailureKind::Http {
                            status: r.status().as_u16(),
                        });
                    }
                    drop(r);
                    self.feedback.retry();
                    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                    continue;
                }
                Ok(r) => self.read_body(start, end, r, &mut buffer).await,
                Err(e) => Err(e),
            };
            match result {
                Ok(()) => return Ok(buffer),
                Err(SourceFailureKind::Transport(_)) if !retried => {
                    self.feedback.retry();
                    buffer.clear();
                }
                Err(e) => return Err(e),
            }
        }
        unreachable!("second attempt returns a result")
    }

    async fn read_body(
        &self,
        start: u64,
        end: u64,
        mut response: Response,
        data: &mut Vec<u8>,
    ) -> Result<(), SourceFailureKind> {
        if response.status() != StatusCode::PARTIAL_CONTENT
            || validate(&response, start, end, Some(self.total)).is_none()
            || self
                .tag
                .as_ref()
                .is_some_and(|tag| response.headers().get(ETAG) != Some(tag))
        {
            return Err(SourceFailureKind::Protocol(
                "inconsistent range response".into(),
            ));
        }
        let len = (end - start + 1) as usize;
        while let Some(bytes) = response.chunk().await.map_err(transport)? {
            if bytes.len() > len - data.len() {
                return Err(SourceFailureKind::Protocol("oversized range".into()));
            }
            data.extend_from_slice(&bytes);
            self.feedback.record(bytes.len() as u64);
        }
        if data.len() != len {
            return Err(SourceFailureKind::Transport("incomplete range".into()));
        }
        Ok(())
    }
}
