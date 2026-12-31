// Upstream MIT; see LICENSE-Starling-MIT and PROVENANCE.md.
/// Keep only candidates that can still enter the nearest `room`. Periodic
/// selection limits scratch growth without maintaining a heap for each push.
/// After partitioning, `cutoff` is an upper bound on the final last winner.
#[inline]
pub(super) fn push_nearest<T: Ord + Copy>(
    candidates: &mut Vec<T>,
    room: usize,
    cutoff: &mut Option<T>,
    value: T,
) {
    if room == 0 || cutoff.as_ref().is_some_and(|limit| value >= *limit) {
        return;
    }
    candidates.push(value);
    if candidates.len() >= room.saturating_mul(2).max(32) {
        let (_, last, _) = candidates.select_nth_unstable(room - 1);
        *cutoff = Some(*last);
        candidates.truncate(room);
    }
}

/// The nearest `room` of the `candidates`, ordered: the light and mesh
/// stages submit bounded work, chosen from everything that is ready each
/// `update`, so what runs is always the nearest of what is left — chosen
/// again, from the current centre, as capacity frees, the way vanilla's
/// chunk task queues follow the current ticket levels. The selection is
/// O(n); the sort orders only what is submitted.
pub(super) fn nearest_first<T: Ord>(candidates: &mut Vec<T>, room: usize) {
    if candidates.len() > room {
        candidates.select_nth_unstable(room);
        candidates.truncate(room);
    }
    candidates.sort_unstable();
}

