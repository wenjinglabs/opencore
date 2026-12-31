// Original test code appended to the verified module. Mock handles, not real GPU buffers.
const SIZE: u64 = 4 << 20;
const VERTS: u64 = SIZE / 4;

fn cached(a: &Arena) -> u64 {
    #[cfg(spare_candidate)]
    {
        a.spare_bytes()
    }
    #[cfg(not(spare_candidate))]
    {
        a.spare.as_ref().map_or(0, wgpu::Buffer::size)
    }
}
fn buffer_sum(b: &[wgpu::Buffer]) -> u64 {
    b.iter().map(wgpu::Buffer::size).sum()
}

fn regular(d: &wgpu::Device) -> Arena {
    Arena::indices(d, VERTS, false)
}

fn normal() {
    let d = wgpu::Device::default();
    let mut e = wgpu::CommandEncoder::default();
    let mut a = regular(&d);
    a.prewarm(&d);
    a.prewarm(&d);
    assert_eq!((d.calls.get(), a.bytes(), cached(&a)), (1, 0, SIZE));
    a.spare.as_ref().unwrap().put(0, 0x577);
    a.sources_enabled = true;
    let (pg, start) = a.alloc(&d, &mut e, VERTS).unwrap();
    assert_eq!((start, a.buffer(pg).read(0)), (0, 0x577));
    assert_eq!((a.bytes(), cached(&a)), (SIZE + SIZE / 2, 0));
    a.release(pg, start, VERTS);
    assert!(a.trim().is_empty());
    assert_eq!((d.calls.get(), a.bytes(), cached(&a)), (2, 0, SIZE));
    let (pg, _) = a.alloc(&d, &mut e, VERTS).unwrap();
    assert_eq!(a.buffer(pg).read(0), 0x577);
    assert!(a.clear().is_empty());
    assert_eq!((d.calls.get(), a.bytes(), cached(&a)), (3, 0, SIZE));
    println!(
        "default: prewarm reuse; trim/clear keep only eligible geometry; sidecar/live/spare separated"
    );
}

#[cfg(spare_candidate)]
fn pressure() {
    let d = wgpu::Device::default();
    let mut e = wgpu::CommandEncoder::default();
    let mut g: Graveyard<wgpu::Buffer> = Graveyard::default();
    let mut a = regular(&d);
    a.prewarm(&d);
    a.spare.as_ref().unwrap().put(0, 0xABCD);
    let b = a.set_spare_pressure(true).unwrap();
    assert_eq!(
        (a.bytes(), a.spare_bytes(), b.size(), b.read(0)),
        (0, 0, SIZE, 0xABCD)
    );
    g.add([b]);
    for _ in 0..GRAVE_FRAMES - 1 {
        assert!(g.advance().is_empty());
    }
    let got = g.advance();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].read(0), 0xABCD);
    drop(got); // mock handle out of the application retirement queue; not a real GPU fence.
    assert!(a.set_spare_pressure(true).is_none());
    for _ in 0..3 {
        a.prewarm(&d);
    }
    assert_eq!(d.calls.get(), 1);

    a.sources_enabled = true;
    let (pg, at) = a.alloc(&d, &mut e, VERTS).unwrap();
    a.buffer(pg).put(0, 12345);
    a.sources(pg).unwrap().put(0, 6789);
    for pressure in [false, false, true, true] {
        assert!(a.set_spare_pressure(pressure).is_none());
        a.prewarm(&d);
        assert_eq!(
            (a.bytes(), a.spare_bytes(), d.calls.get()),
            (SIZE + SIZE / 2, 0, 3)
        );
        assert_eq!(a.buffer(pg).read(0), 12345);
        assert_eq!(a.sources(pg).unwrap().read(0), 6789);
    }
    a.release(pg, at, VERTS);
    let freed = a.trim();
    assert_eq!(freed.len(), 1);
    assert_eq!(freed[0].read(0), 12345);
    assert_eq!((a.bytes(), a.spare_bytes()), (0, 0));
    a.prewarm(&d);
    assert_eq!(d.calls.get(), 3);
    a.alloc(&d, &mut e, VERTS).unwrap();
    assert_eq!(buffer_sum(&a.clear()), SIZE);
    assert_eq!(a.spare_bytes(), 0);
    let n = d.calls.get();
    assert!(a.set_spare_pressure(false).is_none());
    assert!(a.set_spare_pressure(false).is_none());
    assert_eq!((a.spare_bytes(), d.calls.get()), (0, n));
    a.prewarm(&d);
    assert_eq!((a.spare_bytes(), d.calls.get()), (SIZE, n + 1));
    println!(
        "pressure: exact spare handle returned once; normal retirement ordering; stable live geometry/sidecar; no eager recovery"
    );
}
fn eligibility() {
    for which in ["noneligible", "host", "oversize"] {
        let d = wgpu::Device::default();
        let mut e = wgpu::CommandEncoder::default();
        let mut a = if which == "noneligible" {
            Arena::translucent_indices(&d, VERTS)
        } else {
            regular(&d)
        };
        #[cfg(spare_candidate)]
        {
            assert!(a.set_spare_pressure(true).is_none());
            assert!(a.set_spare_pressure(false).is_none());
        }
        if which == "host" {
            d.spill_only.set(true);
        }
        let n = if which == "oversize" {
            2 * VERTS
        } else {
            VERTS
        };
        let (pg, st) = a.alloc(&d, &mut e, n).unwrap();
        assert_eq!(a.pages[pg as usize].as_ref().unwrap().host, which == "host");
        a.release(pg, st, n);
        let b = a.trim();
        assert_eq!(buffer_sum(&b), n * 4);
        assert_eq!(cached(&a), 0);
    }
    println!(
        "eligibility: non-spare arenas, host pages and differently sized pages are never retained"
    );
}
fn churn(pressure: bool) {
    let d = wgpu::Device::default();
    let mut e = wgpu::CommandEncoder::default();
    let mut g: Graveyard<wgpu::Buffer> = Graveyard::default();
    let mut a = regular(&d);
    #[cfg(spare_candidate)]
    {
        assert!(a.set_spare_pressure(pressure).is_none());
    }
    #[cfg(not(spare_candidate))]
    {
        assert!(!pressure);
    }
    let mut pending = 0;
    let mut peak = 0;
    let mut total_retired = 0;
    for f in 0..32 {
        let (pg, _) = a.alloc(&d, &mut e, VERTS).unwrap();
        a.buffer(pg).put(0, f);
        peak = peak.max(a.bytes() + cached(&a) + pending);
        let b = a.clear();
        pending += buffer_sum(&b);
        total_retired += buffer_sum(&b);
        g.add(b);
        peak = peak.max(a.bytes() + cached(&a) + pending);
        pending -= buffer_sum(&g.advance());
    }
    for _ in 0..GRAVE_FRAMES {
        pending -= buffer_sum(&g.advance());
    }
    assert_eq!(pending, 0);
    assert_eq!(e.copy_ops, 0);
    assert_eq!(
        (d.made.get(), total_retired, cached(&a), peak),
        if pressure {
            (32 * SIZE, 32 * SIZE, 0, 4 * SIZE)
        } else {
            (SIZE, 0, SIZE, SIZE)
        }
    );
    println!(
        "churn: pressure={pressure} frames=32 logical_geom_alloc_total={} handed_to_graveyard_total={} spare_after_drain={} observed_live_spare_retired_peak={}",
        d.made.get(),
        total_retired,
        cached(&a),
        peak
    );
}
pub(crate) fn probe_main() {
    normal();
    eligibility();
    churn(false);
    #[cfg(spare_candidate)]
    {
        pressure();
        churn(true);
    }
}
