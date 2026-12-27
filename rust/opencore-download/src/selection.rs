//! Timings are scoped to a route, redirect policy and file size class.
//! Small files learn from useful work. Large files can race two bounded reads.
use crate::{ranges, DownloadResult, Downloader, SourceFailureKind};
use reqwest::header::{ACCEPT_ENCODING, RANGE};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(super) const LARGE: u64 = 4 * 1024 * 1024;
const SAMPLE: u64 = 128 * 1024;
const REFRESH: Duration = Duration::from_secs(120);
const COOL_DOWN: Duration = Duration::from_secs(45);

#[derive(Default)]
pub(super) struct Selector {
    stats: Mutex<Stats>,
    sampling: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct Stats {
    rate: [Option<f64>; 2],
    failed: [Option<Instant>; 2],
    turns: u64,
    last: Option<Instant>,
    winner: Option<(bool, Instant)>,
}

impl Stats {
    fn pick(&mut self, now: Instant) -> bool {
        if self.last.is_some_and(|t| now.duration_since(t) >= REFRESH) {
            *self = Self::default();
        }
        self.last = Some(now);
        self.turns = self.turns.wrapping_add(1);
        let [origin, mirror] = self.rate;
        match (origin, mirror) {
            (Some(a), Some(b)) => (b > a) ^ self.turns.is_multiple_of(64),
            _ => self.turns.is_multiple_of(2),
        }
    }
}

impl Selector {
    pub async fn prefer_mirror(
        &self,
        client: &Downloader,
        urls: [&str; 2],
        size: u64,
        part: &std::path::Path,
    ) -> bool {
        // Only one caller probes a route. Cancellation releases both guards.
        let sampling = self.sampling.try_lock();
        let fallback = {
            let mut s = self.stats.lock().unwrap();
            let now = Instant::now();
            let choice = s.pick(now);
            let blocked = s
                .failed
                .map(|v| v.is_some_and(|t| now.duration_since(t) < COOL_DOWN));
            if blocked[0] || blocked[1] {
                return blocked[0] && !blocked[1];
            }
            if size < LARGE {
                return choice;
            }
            if let Some((winner, at)) = s.winner {
                if now.duration_since(at) < REFRESH {
                    return winner;
                }
            }
            if sampling.is_err() {
                return choice;
            }
            choice
        };
        // A complete or partially downloaded file must not require extra
        // traffic. Never wait for a spare slot when the batch already fills it.
        if tokio::fs::metadata(part).await.is_ok_and(|m| m.len() > 0) {
            return fallback;
        }
        let Ok(_spare) = client.slots.try_acquire() else {
            return fallback;
        };
        let race = async {
            let original = sample(client, urls[0], size);
            let alternative = sample(client, urls[1], size);
            tokio::pin!(original, alternative);
            tokio::select! {
                ok = &mut original => if ok {Some(false)} else {alternative.await.then_some(true)},
                ok = &mut alternative => if ok {Some(true)} else {original.await.then_some(false)},
            }
        };
        let result = tokio::time::timeout(Duration::from_secs(3), race)
            .await
            .ok()
            .flatten();
        let mut s = self.stats.lock().unwrap();
        // Even if both servers ignore Range, avoid probing on every file.
        let winner = result.unwrap_or(fallback);
        s.winner = Some((winner, Instant::now()));
        winner
    }

    pub fn record(
        &self,
        mirror: bool,
        elapsed: Duration,
        result: &Result<DownloadResult, SourceFailureKind>,
    ) {
        let mut s = self.stats.lock().unwrap();
        let i = usize::from(mirror);
        match result {
            Ok(done) => {
                let bytes = done.bytes.saturating_sub(done.resumed_from);
                if bytes == 0 {
                    return;
                }
                s.failed[i] = None;
                // Tiny assets are latency-bound. Normalize to a minimum work unit.
                let rate = bytes.max(32768) as f64 / elapsed.as_secs_f64().max(0.001);
                let old = s.rate[i].unwrap_or(rate);
                s.rate[i] = Some(0.7 * old + 0.3 * rate);
                if rate < old * 0.45 && s.winner.is_some_and(|(m, _)| m == mirror) {
                    s.winner = None;
                }
            }
            Err(SourceFailureKind::LocalIo(_)) => {}
            Err(_) => {
                s.failed[i] = Some(Instant::now());
                s.rate[i] = None;
                s.winner = None;
            }
        }
    }
}

async fn sample(client: &Downloader, url: &str, size: u64) -> bool {
    let Ok(mut res) = client
        .client
        .get(url)
        .header(ACCEPT_ENCODING, "identity")
        .header(RANGE, format!("bytes=0-{}", SAMPLE - 1))
        .send()
        .await
    else {
        return false;
    };
    if res.status() != reqwest::StatusCode::PARTIAL_CONTENT
        || ranges::validate(&res, 0, SAMPLE - 1, Some(size)).is_none()
    {
        return false;
    }
    let mut consumed = 0;
    while consumed < SAMPLE {
        let Ok(Some(chunk)) = res.chunk().await else {
            return false;
        };
        consumed += chunk.len() as u64;
    }
    consumed == SAMPLE
}
