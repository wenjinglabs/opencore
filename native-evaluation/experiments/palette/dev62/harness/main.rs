//! Asset-free deterministic host microprobe. Each section is 16³ cells.
use section_probe::paletted::{PalettedContainer as Section, Strategy};
use std::{
    hint::black_box,
    mem::size_of,
    time::{Duration, Instant},
};

const CELLS: usize = 16 * 16 * 16;
const WINDOW: usize = 32;
const GENERATIONS: usize = 96;
const ROW: usize = 16;
const TICKS: usize = 8;
const PAIRS: usize = 11;

fn initial(serial: usize, i: usize) -> u32 {
    let n = [1, 4, 64, 512][serial % 4];
    ((i * 13 + serial * 7) % n) as u32
}

fn incoming(serial: usize) -> Section {
    let mut c = if serial % 4 == 0 {
        Section::new(Strategy::blocks(16), 0)
    } else {
        let values = (0..CELLS).map(|i| initial(serial, i)).collect::<Vec<_>>();
        Section::from_values(Strategy::blocks(16), &values)
    };
    // The first quarter stays homogeneous. The other three get a single edit.
    // Validate the old value and every cell after writing, outside the timing loop.
    let target = serial * 47 % CELLS;
    let edit = serial % 4 != 0;
    if edit {
        assert_eq!(c.set(target, 16000), initial(serial, target));
    }
    let mut row = [0; ROW];
    for start in (0..CELLS).step_by(ROW) {
        c.get_run(start, &mut row);
        for (offset, &value) in row.iter().enumerate() {
            let i = start + offset;
            let expected = if edit && i == target {
                16000
            } else {
                initial(serial, i)
            };
            assert_eq!(value, expected);
            assert_eq!(c.get(i), expected);
        }
    }
    c
}

// Identical visitation and summation order; every 16-cell row is contiguous.
// This is not a full chunk/light/meshing benchmark, nor a renderer or tick loop.
fn rows<const BATCH: bool>(sections: &[Section]) -> u64 {
    let mut sum = 0u64;
    let mut scratch = [0; ROW];
    for s in sections {
        for start in (0..CELLS).step_by(ROW) {
            if BATCH {
                s.get_run(start, &mut scratch);
                for &v in &scratch {
                    sum += u64::from(v);
                }
            } else {
                for i in start..start + ROW {
                    sum += u64::from(s.get(i));
                }
            }
        }
    }
    sum
}

fn trial<const BATCH: bool>(sections: &[Section], expected: u64) -> Duration {
    let start = Instant::now();
    for _ in 0..TICKS {
        assert_eq!(black_box(rows::<BATCH>(black_box(sections))), expected);
    }
    start.elapsed()
}

fn main() {
    let mut active: Vec<Section> = Vec::with_capacity(WINDOW);
    let mut high_water = 0usize;
    for serial in 0..GENERATIONS {
        let s = incoming(serial);
        if active.len() < WINDOW {
            active.push(s);
        } else {
            active[serial % WINDOW] = s;
        }
        high_water = high_water.max(active.iter().map(Section::heap_bytes).sum());
    }
    let expected = rows::<false>(&active);
    assert_eq!(rows::<true>(&active), expected);
    assert_eq!(active.len(), WINDOW);
    println!(
        "sections_created={GENERATIONS} resident={WINDOW} cells_per_section={CELLS} checksum={expected}"
    );
    println!(
        "max_after_insert_reported_storage_heap_B={high_water} ring_slots_B={} flat_u32_payload_B={}",
        size_of::<Section>() * active.capacity(),
        WINDOW * CELLS * size_of::<u32>()
    );
    println!(
        "storage_heap excludes struct slots, allocator overhead, temporary build allocations and TLS; not RSS."
    );
    let _ = trial::<false>(&active, expected);
    let _ = trial::<true>(&active, expected);
    let (mut singles, mut batches) = (Vec::new(), Vec::new());
    for pair in 0..PAIRS {
        let (a, b) = if pair % 2 == 0 {
            let a = trial::<false>(&active, expected);
            let b = trial::<true>(&active, expected);
            (a, b)
        } else {
            let b = trial::<true>(&active, expected);
            let a = trial::<false>(&active, expected);
            (a, b)
        };
        singles.push(a.as_nanos());
        batches.push(b.as_nanos());
        println!(
            "pair={} scalar_ns={} row16_ns={}",
            pair + 1,
            a.as_nanos(),
            b.as_nanos()
        );
    }
    singles.sort_unstable();
    batches.sort_unstable();
    println!(
        "checksum={} each_trial_cells={} scalar_median_ns={} row16_median_ns={}",
        expected,
        WINDOW * CELLS * TICKS,
        singles[PAIRS / 2],
        batches[PAIRS / 2]
    );
}
