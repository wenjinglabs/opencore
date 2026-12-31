// Original experimental selector. One pass; no engine dependency or extra buffers.
pub struct Adaptive<T: Ord + Copy> {
    buf: Vec<T>,
    room: usize,
    // While descending, cursor is the oldest retained item when full, else 0.
    cursor: usize,
    descending: bool,
    cutoff: Option<T>,
}

impl<T: Ord + Copy> Adaptive<T> {
    #[inline]
    pub fn new(room: usize) -> Self {
        Self::with_scratch(room, Vec::new())
    }

    /// An existing allocation is retained; neither room nor input length is reserved.
    #[inline]
    pub fn with_scratch(room: usize, mut scratch: Vec<T>) -> Self {
        scratch.clear();
        Self { buf: scratch, room, cursor: 0, descending: true, cutoff: None }
    }

    #[inline]
    pub fn push(&mut self, value: T) {
        if self.room == 0 { return; }
        if self.descending {
            let len = self.buf.len();
            if len == 0 {
                self.buf.push(value);
                return;
            }
            // The newest (minimum) item is immediately before cursor in the ring.
            let prev = if self.cursor == 0 { len - 1 } else { self.cursor - 1 };
            if value <= self.buf[prev] {
                if len < self.room {
                    self.buf.push(value);
                } else {
                    self.buf[self.cursor] = value;
                    self.cursor += 1;
                    if self.cursor == len { self.cursor = 0; }
                }
                return;
            }
            // Irreversible transition, with exactly the prefix winners present.
            // The order of these items is immaterial to unordered partitioning.
            if len == self.room {
                self.cutoff = Some(self.buf[self.cursor]);
            }
            self.descending = false;
        }
        if self.cutoff.as_ref().is_some_and(|&limit| value >= limit) { return; }
        self.buf.push(value);
        if self.buf.len() >= self.room.saturating_mul(2).max(32) {
            // A later ordered run may dominate all earlier records even if the
            // very first pair was inverted. Attempt re-entry only at an existing
            // prune boundary; ordinary shuffled tails usually fail on the first
            // or second adjacent comparison. Never infer order from a sample.
            let start = self.buf.len() - self.room;
            let tail = &self.buf[start..];
            if tail.windows(2).all(|pair| pair[0] >= pair[1])
                && self.buf[..start].iter().all(|&prior| tail[0] <= prior)
            {
                self.buf.copy_within(start.., 0);
                self.buf.truncate(self.room);
                self.cursor = 0;
                self.cutoff = None;
                self.descending = true;
                return;
            }
            let (_, kth, _) = self.buf.select_nth_unstable(self.room - 1);
            self.cutoff = Some(*kth);
            self.buf.truncate(self.room);
        }
    }

    /// Sorted winners, with ordinary Vec capacity available for measurement or reuse.
    #[inline]
    pub fn finish(mut self) -> Vec<T> {
        if self.descending {
            if self.cursor != 0 { self.buf.rotate_left(self.cursor); }
            self.buf.reverse();
        } else {
            if self.buf.len() > self.room {
                self.buf.select_nth_unstable(self.room);
                self.buf.truncate(self.room);
            }
            self.buf.sort_unstable();
        }
        self.buf
    }
}
