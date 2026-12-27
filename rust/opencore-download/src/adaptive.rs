//! Feedback for a file or batch. Count useful response bytes, not TCP connections:
//! multiple HTTP/2 streams may all share a single socket.
use super::{DownloadError, DownloadResult, SourceFailureKind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, SemaphorePermit};

// MemTotal excludes reserved memory, so allow headroom below marketed capacities.
pub(super) fn device_slots(cpus: usize, meminfo: &str) -> usize {
    let mib = meminfo
        .lines()
        .find_map(|line| {
            let mut fields = line.strip_prefix("MemTotal:")?.split_whitespace();
            let kib = fields.next()?.parse::<u64>().ok()?;
            (fields.next()? == "kB").then_some(kib / 1024)
        })
        .unwrap_or_default();
    match (cpus, mib) {
        (8.., 6656..) => 16,
        (4.., 3328..) => 12,
        _ => super::DEFAULT_MAX_CONCURRENCY,
    }
}
const MIN_GAIN: f64 = 1.12;
const HOLD_WINDOWS: u8 = 4;

#[derive(Default)]
struct Policy {
    /// Previous trial's lane count and aggregate bytes/s.
    compare: Option<(usize, f64)>,
    average: f64,
    hold: u8,
    slow: u8,
}

impl Policy {
    fn settle(&mut self, rate: f64, lanes: usize) -> usize {
        self.average = rate;
        self.hold = HOLD_WINDOWS;
        self.slow = 0;
        lanes
    }

    fn pressure(&mut self, lanes: usize, floor: usize) -> usize {
        self.compare = None;
        self.settle(0.0, (lanes / 2).max(floor))
    }

    fn observe(&mut self, lanes: usize, rate: f64, floor: usize, ceiling: usize) -> usize {
        if let Some((previous, base)) = self.compare.take() {
            if lanes > previous && rate < base * MIN_GAIN {
                // Growth didn't pay off. See if we can also save a slot below the baseline.
                if previous > floor {
                    self.compare = Some((previous, base));
                    return (previous / 2).max(floor);
                }
                return self.settle(base, previous);
            }
            if lanes > previous && lanes < ceiling && rate >= base * 1.5 {
                // Strong recovery after a one-lane trial. Probe the next step
                // without waiting through another full cooldown.
                self.average = rate;
                self.compare = Some((lanes, rate));
                return lanes.saturating_mul(2).min(ceiling);
            }
            if lanes < previous && rate * MIN_GAIN < base {
                return self.settle(base, previous);
            }
            return self.settle(rate, lanes);
        }
        if self.average > 0.0 && rate < self.average * 0.72 {
            self.slow += 1;
            if self.slow >= 2 {
                // The link changed. Retest with fewer streams before ramping up.
                return self.pressure(lanes, floor);
            }
        } else {
            self.slow = 0;
        }
        self.average = if self.average == 0.0 {
            rate
        } else {
            0.75 * self.average + 0.25 * rate
        };
        if self.hold > 0 {
            self.hold -= 1;
        } else if self.slow == 0 && lanes < ceiling {
            self.compare = Some((lanes, self.average));
            return lanes.saturating_mul(2).min(ceiling);
        }
        lanes
    }
}

/// Small files can finish in bursts. Average several turns of the queue and
/// exclude cached prefixes. Leave short batches alone: there is no time for a
/// meaningful before/after comparison. Two slots keep a slow head from blocking
/// everything behind it, unless the caller explicitly requested serial work.
pub(super) struct Batch {
    width: usize,
    ceiling: usize,
    adaptive: bool,
    policy: Policy,
    started: Instant,
    bytes: u64,
    files: usize,
}

impl Batch {
    pub(super) fn new(count: usize, max: usize) -> Self {
        let ceiling = max.max(1);
        let adaptive = count >= ceiling.saturating_mul(4) && ceiling > 2;
        Self {
            width: if adaptive {
                (ceiling / 2).max(2)
            } else {
                ceiling
            },
            ceiling,
            adaptive,
            policy: Policy::default(),
            started: Instant::now(),
            bytes: 0,
            files: 0,
        }
    }

    pub(super) fn width(&self) -> usize {
        self.width
    }

    pub(super) fn complete(
        &mut self,
        result: &Result<DownloadResult, DownloadError>,
        remaining: usize,
    ) {
        if !self.adaptive || remaining < self.ceiling.saturating_mul(2) {
            return;
        }
        let next = match result {
            Ok(done) if done.bytes > done.resumed_from => {
                self.bytes += done.bytes - done.resumed_from;
                self.files += 1;
                if self.files < self.width * 2
                    || self.started.elapsed() < Duration::from_millis(120)
                {
                    return;
                }
                // Tiny assets are dominated by a request round trip. Below
                // 32 KiB per response, compare completed files per second
                // instead of treating a run of smaller files as congestion.
                // Scale both regimes to the same units at that boundary.
                let work = self
                    .bytes
                    .max((self.files as u64).saturating_mul(32 * 1024));
                let rate = work as f64 / self.started.elapsed().as_secs_f64();
                self.policy.observe(self.width, rate, 2, self.ceiling)
            }
            Err(DownloadError::AllSourcesFailed { failures })
                if failures.iter().any(|err| {
                    matches!(
                        err.kind,
                        SourceFailureKind::Transport(_)
                            | SourceFailureKind::Http {
                                status: 408 | 429 | 500..=599
                            }
                    )
                }) =>
            {
                self.policy.pressure(self.width, 2)
            }
            _ => return,
        };
        self.width = next;
        self.started = Instant::now();
        self.bytes = 0;
        self.files = 0;
    }
}

/// Shared by the range workers. Record a retry before waiting for backoff,
/// so a faster sibling cannot expand the window while the origin is busy.
#[derive(Default)]
pub(super) struct Feedback {
    received: AtomicU64,
    pressure: AtomicBool,
}

impl Feedback {
    pub(super) fn record(&self, bytes: u64) {
        self.received.fetch_add(bytes, Ordering::Relaxed);
    }

    pub(super) fn retry(&self) {
        self.pressure.store(true, Ordering::Relaxed);
    }
}

/// The parent owns the first slot. Extra slots are borrowed without waiting.
/// Shrinking drains in-flight work before a permit can be reused elsewhere.
pub(super) struct Window<'a> {
    ceiling: usize,
    pool: &'a Semaphore,
    extra: Vec<SemaphorePermit<'a>>,
    lanes: usize,
    policy: Policy,
    epoch: u64,
    started: Option<Instant>,
    feedback: &'a Feedback,
    baseline: u64,
    samples: usize,
}

impl<'a> Window<'a> {
    pub(super) fn new(
        pool: &'a Semaphore,
        second: SemaphorePermit<'a>,
        feedback: &'a Feedback,
        slots: usize,
    ) -> Self {
        Self {
            ceiling: (slots / 2).clamp(2, 8),
            pool,
            extra: vec![second],
            lanes: 2,
            policy: Policy::default(),
            epoch: 0,
            started: None,
            feedback,
            baseline: 0,
            samples: 0,
        }
    }

    pub(super) fn lanes(&self) -> usize {
        self.lanes
    }

    pub(super) fn dispatched(&mut self) -> u64 {
        // Time spent draining old requests after a downshift is not part of
        // the next trial. Start that trial when it can actually send data.
        if self.started.is_none() {
            self.baseline = self.feedback.received.load(Ordering::Relaxed);
            self.started = Some(Instant::now());
        }
        self.epoch
    }

    pub(super) fn release_idle(&mut self, occupied: usize) {
        self.extra.truncate(occupied.max(self.lanes) - 1);
    }

    pub(super) fn complete(&mut self, epoch: u64, unscheduled: u64) {
        // A sample spanning two widths cannot measure either of them.
        if epoch != self.epoch || unscheduled == 0 {
            return;
        }
        let retried = self.feedback.pressure.swap(false, Ordering::Relaxed);
        self.samples += 1;
        if !retried && self.samples < self.lanes.max(2) {
            return;
        }
        // Count bytes crossing the wire, including progress on unfinished
        // ranges. Counting whole completions biases trials with staggered starts.
        let received = self.feedback.received.load(Ordering::Relaxed);
        let bytes = received.saturating_sub(self.baseline);
        let now = Instant::now();
        let target = if retried {
            self.policy.pressure(self.lanes, 1)
        } else {
            if bytes == 0 {
                return;
            }
            let elapsed = now
                .duration_since(self.started.expect("sample has a dispatch"))
                .as_secs_f64()
                .max(0.000001);
            self.policy
                .observe(self.lanes, bytes as f64 / elapsed, 1, self.ceiling)
        };
        let desired = if target > self.lanes && unscheduled < target as u64 {
            self.lanes
        } else {
            target
        };
        while self.extra.len() + 1 < desired {
            let Ok(permit) = self.pool.try_acquire() else {
                break;
            };
            self.extra.push(permit);
        }
        let actual = desired.min(1 + self.extra.len());
        if actual == self.lanes && target != actual {
            // No spare permits or too little work left. Defer the experiment.
            self.policy.compare = None;
        }
        if self.lanes != actual {
            self.lanes = actual;
            self.epoch += 1;
            self.started = None;
        } else {
            self.started = Some(now);
        }
        self.baseline = received;
        self.samples = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_useful_parallelism_and_ignores_a_single_slow_sample() {
        let mut p = Policy::default();
        assert_eq!(p.observe(2, 20.0, 1, 4), 4);
        assert_eq!(p.observe(4, 36.0, 1, 4), 4);
        assert_eq!(p.observe(4, 12.0, 1, 4), 4);
        assert_eq!(p.observe(4, 35.0, 1, 4), 4);
        assert_eq!(p.observe(4, 12.0, 1, 4), 4);
        assert_eq!(p.observe(4, 11.0, 1, 4), 2);
    }

    #[test]
    fn prefers_one_on_a_shared_bottleneck_and_retests_after_cooldown() {
        let mut p = Policy::default();
        assert_eq!(p.observe(2, 100.0, 1, 4), 4);
        assert_eq!(p.observe(4, 102.0, 1, 4), 1);
        assert_eq!(p.observe(1, 99.0, 1, 4), 1);
        for _ in 0..HOLD_WINDOWS {
            assert_eq!(p.observe(1, 100.0, 1, 4), 1);
        }
        assert_eq!(p.observe(1, 100.0, 1, 4), 2);
        assert_eq!(p.observe(2, 180.0, 1, 4), 4);
        assert_eq!(p.observe(4, 320.0, 1, 4), 4);
    }

    #[test]
    fn returns_to_two_when_a_third_or_fourth_stream_adds_little() {
        let mut p = Policy::default();
        assert_eq!(p.observe(2, 40.0, 1, 4), 4);
        assert_eq!(p.observe(4, 41.0, 1, 4), 1);
        assert_eq!(p.observe(1, 20.0, 1, 4), 2);
        assert_eq!(p.pressure(2, 1), 1);
        assert_eq!(p.observe(1, 10.0, 1, 4), 1);
    }

    #[test]
    fn batches_respect_limits_cache_hits_pressure_and_short_queues() {
        assert_eq!(Batch::new(10, 8).width(), 8);
        assert_eq!(Batch::new(2000, 1).width(), 1);
        let mut b = Batch::new(500, 8);
        let mut file = DownloadResult {
            path: "test".into(),
            source: "local".into(),
            bytes: 1000,
            resumed_from: 1000,
            sha1: None,
            sha256: None,
            sha512: None,
        };
        b.started -= Duration::from_millis(500);
        for _ in 0..10 {
            b.complete(&Ok(file.clone()), 300);
        }
        assert_eq!(b.files, 0);
        assert_eq!(b.width(), 4);
        file.resumed_from = 700;
        for _ in 0..7 {
            b.complete(&Ok(file.clone()), 300);
        }
        assert_eq!(b.bytes, 2100);
        b.complete(&Ok(file), 300);
        assert_eq!(b.width(), 8);
        for width in [4, 2, 2] {
            b.complete(
                &Err(DownloadError::AllSourcesFailed {
                    failures: vec![crate::SourceFailure {
                        url: "local".into(),
                        kind: SourceFailureKind::Http { status: 429 },
                    }],
                }),
                300,
            );
            assert_eq!(b.width(), width);
        }
    }

    #[test]
    fn more_small_files_per_second_is_a_gain_even_when_their_sizes_drop() {
        let mut batch = Batch::new(512, 8);
        let mut group = |count, size| {
            let item = Ok(DownloadResult {
                path: "asset".into(),
                source: "local".into(),
                bytes: size,
                resumed_from: 0,
                sha1: None,
                sha256: None,
                sha512: None,
            });
            for _ in 1..count {
                batch.complete(&item, 200);
            }
            batch.started -= Duration::from_secs(1);
            batch.complete(&item, 200);
            batch.width()
        };
        assert_eq!(group(12, 32768), 8);
        assert_eq!(group(24, 2048), 8);
        assert_eq!(group(22, 4096), 8);
        assert_eq!(group(22, 8192), 8);
        assert_eq!(group(22, 2048), 8);
    }

    #[test]
    fn device_ceiling_and_throughput_trials() {
        for (cpus, mib, expected) in [(8, 7168, 16), (4, 3550, 12), (8, 2048, 8), (2, 8192, 8)] {
            let budget = device_slots(cpus, &format!("MemTotal:  {} kB", mib * 1024));
            assert_eq!(budget, expected);
            let slots = Semaphore::new(budget);
            let feedback = Feedback::default();
            let mut w = Window::new(&slots, slots.try_acquire().unwrap(), &feedback, budget);
            for bytes in [1000, 2000, 4000] {
                let epoch = w.dispatched();
                w.started = Some(Instant::now() - Duration::from_secs(1));
                feedback.record(bytes);
                for _ in 0..w.lanes() {
                    w.complete(epoch, 100);
                }
            }
            assert_eq!(w.lanes(), expected / 2);
            feedback.retry();
            let epoch = w.dispatched();
            w.complete(epoch, 100);
            assert_eq!(w.lanes(), expected / 4);
        }
        assert_eq!(device_slots(16, ""), 8);
    }

    #[test]
    fn includes_partial_bytes_from_unfinished_workers_in_the_trial() {
        let slots = Semaphore::new(4);
        let _first = slots.try_acquire().unwrap();
        let feedback = Feedback::default();
        let mut w = Window::new(&slots, slots.try_acquire().unwrap(), &feedback, 8);
        let step = |w: &mut Window<'_>, amount: u64| {
            let epoch = w.dispatched();
            w.started = Some(Instant::now() - Duration::from_secs(1));
            feedback.record(amount);
            for _ in 0..w.lanes() {
                w.complete(epoch, 20);
            }
        };
        step(&mut w, 2_000);
        assert_eq!(w.lanes(), 4);
        // The second window includes in-progress bytes and excludes the first 2000.
        step(&mut w, 3_400);
        assert_eq!(w.lanes(), 4);
        assert!((3300.0..=3400.0).contains(&w.policy.average));
    }

    #[test]
    fn stale_workers_cannot_reopen_slots_or_leak_permits() {
        let slots = Semaphore::new(4);
        let _first = slots.try_acquire().unwrap();
        let feedback = Feedback::default();
        let mut w = Window::new(&slots, slots.try_acquire().unwrap(), &feedback, 8);
        assert_eq!(w.dispatched(), 0);
        feedback.record(200);
        w.complete(0, 10);
        w.complete(0, 9);
        assert_eq!(w.lanes(), 4);
        feedback.retry();
        w.complete(1, 8);
        assert_eq!(w.lanes(), 2);
        w.release_idle(3);
        assert_eq!(slots.available_permits(), 1);
        feedback.retry();
        w.complete(1, 7);
        assert_eq!(w.lanes(), 2);
        w.release_idle(2);
        assert_eq!(slots.available_permits(), 2);
        drop(w);
        assert_eq!(slots.available_permits(), 3);
    }
}
