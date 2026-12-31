// Upstream MIT; see LICENSE-Starling-MIT and PROVENANCE.md.
/// Free vertex ranges: start -> length, never adjacent.
#[derive(Debug)]
struct FreeList(BTreeMap<u64, u64>, u64); // .1: upper bound on the longest free range.

impl PartialEq for FreeList {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl FreeList {
    fn new(capacity: u64) -> Self {
        Self(BTreeMap::from([(0, capacity)]), capacity)
    }
    /// First fit.
    fn take(&mut self, len: u64) -> Option<u64> {
        if len > self.1 {
            return None;
        }
        let Some((&start, &free)) = self.0.iter().find(|(_, l)| **l >= len) else {
            // A complete first-fit miss also rules out all larger requests.
            // Learn the threshold without a second pass or work per visited range.
            self.1 = len.saturating_sub(1);
            return None;
        };
        self.0.remove(&start);
        if free > len {
            self.0.insert(start + len, free - len);
        }
        Some(start)
    }
    fn give(&mut self, start: u64, len: u64) {
        let (mut start, mut len) = (start, len);
        if let Some((&prev, &prev_len)) = self.0.range(..start).next_back()
            && prev + prev_len == start
        {
            self.0.remove(&prev);
            start = prev;
            len += prev_len;
        }
        if let Some(next_len) = self.0.remove(&(start + len)) {
            len += next_len;
        }
        self.1 = self.1.max(len); // A merged hole may be larger than the old bound.
        self.0.insert(start, len);
    }
    /// `give` for many ranges: one merge of the sorted ranges into the list,
    /// where giving them one by one costs a few tree lookups each.
    fn give_all(&mut self, mut ranges: Vec<(u64, u64)>) {
        if ranges.len() < 64 {
            for (start, len) in ranges {
                self.give(start, len);
            }
            return;
        }
        ranges.sort_unstable();
        let mut free = std::mem::take(&mut self.0).into_iter().peekable();
        let mut given = ranges.into_iter().peekable();
        let mut merged: Vec<(u64, u64)> = Vec::new();
        loop {
            let next = match (free.peek(), given.peek()) {
                (Some(a), Some(b)) if a.0 <= b.0 => free.next(),
                (_, Some(_)) => given.next(),
                (Some(_), None) => free.next(),
                (None, None) => break,
            };
            let (start, len) = next.expect("peeked");
            match merged.last_mut() {
                Some(last) if last.0 + last.1 == start => last.1 += len,
                _ => merged.push((start, len)),
            }
        }
        // Sorted: the tree is built in one pass.
        self.0 = merged.into_iter().collect();
        // Batch coalescing may join many old holes; learn a new bound on demand.
        self.1 = u64::MAX;
    }
}

