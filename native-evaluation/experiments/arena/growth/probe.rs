// Appended to verified source solely to inspect the allocator state in a mock driver.
struct Live {
    page: u32,
    start: u64,
    len: u64,
    stamp: u32,
}
fn stash(
    ar: &mut Arena,
    d: &wgpu::Device,
    e: &mut wgpu::CommandEncoder,
    n: u64,
    stamp: u32,
) -> Option<Live> {
    let (page, start) = ar.alloc(d, e, n)?;
    let len = Arena::span(n).min(ar.page_limit);
    ar.buffer(page).put(start * ar.stride, stamp);
    ar.buffer(page)
        .put((start + len - 1) * ar.stride, stamp ^ 0xdeadbeef);
    if let Some(s) = ar.sources(page) {
        s.put(start / 4 * 8, stamp)
    }
    Some(Live {
        page,
        start,
        len,
        stamp,
    })
}
fn check(ar: &Arena, live: &[Live]) {
    for (i, h) in live.iter().enumerate() {
        let b = ar.buffer(h.page);
        assert_eq!(b.read(h.start * ar.stride), h.stamp);
        assert_eq!(
            b.read((h.start + h.len - 1) * ar.stride),
            h.stamp ^ 0xdeadbeef
        );
        if let Some(s) = ar.sources(h.page) {
            assert_eq!(s.read(h.start / 4 * 8), h.stamp)
        }
        for j in &live[..i] {
            assert!(h.page != j.page || h.start + h.len <= j.start || j.start + j.len <= h.start);
        }
    }
    for (i, p) in ar
        .pages
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((i, p.as_ref()?)))
    {
        let reserved: u64 = live
            .iter()
            .filter(|h| h.page as usize == i)
            .map(|h| h.len)
            .sum();
        let mut last_end = None;
        let mut free = 0;
        for (&beg, &n) in &p.free.0 {
            assert!(n > 0 && beg + n <= p.capacity && last_end.is_none_or(|end| end < beg));
            last_end = Some(beg + n);
            free += n;
            for h in live.iter().filter(|h| h.page as usize == i) {
                assert!(h.start + h.len <= beg || beg + n <= h.start)
            }
        }
        assert_eq!(reserved + free, p.capacity);
        assert_eq!(bsize(p), p.capacity * ar.stride);
    }
}
fn bsize(p: &Page) -> u64 {
    p.buffer.size()
}

pub(crate) fn probe_main() {
    const M: u64 = 1 << 20; // logical bytes; indices have 4 bytes per vertex
    let candidate = option_env!("IS_CANDIDATE") == Some("yes");
    println!(
        "scenario,ok,alloc_attempts,geom_alloc_bytes,side_alloc_bytes,geom_copy_bytes,side_copy_bytes,live_page_bytes,live_pages,failed_buffer_calls"
    );
    for case in [
        "skip_no_fit",
        "exact_tail",
        "round_exact",
        "interior_not_suffix",
        "closing",
        "sidecar",
        "sidecar_failure",
        "grow_sidecar_lost",
        "exact_sidecar_lost",
        "grow_failure_fallback",
        "new_failure",
        "host_fallback",
        "spare",
        "existing_space",
        "request_above_soft",
        "device_clamp",
        "follow_up",
        "reverse_tradeoff",
        "future_copy_regression",
    ] {
        let d = wgpu::Device::default();
        let mut e = wgpu::CommandEncoder::default();
        let initial = if case == "future_copy_regression" {
            16 * M
        } else {
            24 * M
        };
        let mut ar = Arena::indices(&d, initial / 4, false);
        ar.growth_limit = Some(32 * M / 4); // explicit ARM64 normal-page policy, not a host default
        let mut lives = Vec::new();
        let full = initial / 4;
        let tail = match case {
            "exact_tail"
            | "round_exact"
            | "exact_sidecar_lost"
            | "grow_failure_fallback"
            | "host_fallback"
            | "existing_space" => 2 * M / 4,
            "interior_not_suffix" | "future_copy_regression" => 0,
            "spare" => M / 2 / 4,
            _ => M / 2 / 4,
        };
        let req = match case {
            "round_exact" => 10 * M / 4 - 1,
            "existing_space" => 2 * M / 4,
            "request_above_soft" => 33 * M / 4,
            "device_clamp" => 70 * M / 4,
            "future_copy_regression" => 24 * M / 4,
            _ => 10 * M / 4,
        };
        if case == "device_clamp" {
            ar.page_limit = 64 * M / 4;
        }
        if case == "spare" {
            ar.prewarm(&d);
            assert!(ar.spare.is_some());
        }
        ar.sources_enabled = matches!(
            case,
            "sidecar" | "sidecar_failure" | "exact_sidecar_lost" | "grow_sidecar_lost"
        );
        if case == "interior_not_suffix" {
            // Two live 8 MiB ends and an 8 MiB hole; total free+extension is not a contiguous request.
            let a = stash(&mut ar, &d, &mut e, 8 * M / 4, 1).unwrap();
            let hole = stash(&mut ar, &d, &mut e, 8 * M / 4, 2).unwrap();
            let z = stash(&mut ar, &d, &mut e, 8 * M / 4, 3).unwrap();
            ar.release(hole.page, hole.start, hole.len);
            lives.extend([a, z]);
        } else {
            lives.push(stash(&mut ar, &d, &mut e, full - tail, 1).unwrap());
        }
        let old_made = d.made.get();
        let old_side = d.source_made.get();
        let old_calls = d.calls.get();
        if case == "closing" {
            ar.close(0);
        }
        if case == "grow_failure_fallback" {
            d.denied.borrow_mut().insert((false, 32 * M));
        }
        if case == "new_failure" {
            d.denied.borrow_mut().insert((false, 10 * M));
        }
        if case == "sidecar_failure" {
            d.denied.borrow_mut().insert((true, 5 * M));
        }
        if matches!(case, "exact_sidecar_lost" | "grow_sidecar_lost") {
            d.denied.borrow_mut().insert((true, 16 * M));
        }
        if case == "host_fallback" {
            d.spill_only.set(true);
        }
        let h = stash(&mut ar, &d, &mut e, req, 4);
        assert_eq!(h.is_none(), case == "new_failure");
        let ok = h.is_some();
        if let Some(h) = h {
            lives.push(h)
        }
        if case == "follow_up" || case == "reverse_tradeoff" {
            let n = if case == "reverse_tradeoff" {
                8 * M / 4
            } else {
                M / 4
            };
            lives.push(stash(&mut ar, &d, &mut e, n, 5).unwrap());
            if case == "reverse_tradeoff" {
                lives.push(stash(&mut ar, &d, &mut e, 8 * M / 4, 6).unwrap());
            }
        }
        if case == "future_copy_regression" {
            lives.push(stash(&mut ar, &d, &mut e, 8 * M / 4, 5).unwrap());
            assert_eq!(e.geom_copy, if candidate { 24 * M } else { 16 * M });
            assert_eq!(ar.bytes(), if candidate { 48 * M } else { 56 * M });
        }
        if case == "exact_sidecar_lost" {
            assert!(ar.sources(0).is_none());
        }
        if case == "grow_sidecar_lost" {
            assert_eq!(ar.sources(0).is_some(), candidate);
        }
        check(&ar, &lives);
        if case == "exact_tail" || case == "round_exact" || case == "host_fallback" {
            assert_eq!(ar.pages.len(), 1);
            assert_eq!(e.geom_copy, 24 * M);
        }
        if case == "host_fallback" {
            assert!(ar.pages[0].as_ref().unwrap().host);
        }
        if matches!(
            case,
            "skip_no_fit"
                | "interior_not_suffix"
                | "spare"
                | "new_failure"
                | "sidecar"
                | "sidecar_failure"
                | "device_clamp"
                | "request_above_soft"
        ) {
            assert_eq!(e.geom_copy, if candidate { 0 } else { 24 * M });
        }
        if case == "sidecar" {
            assert_eq!(e.side_copy, if candidate { 0 } else { 12 * M });
        }
        if case == "closing" || case == "grow_failure_fallback" || case == "existing_space" {
            assert_eq!(e.geom_copy, 0);
        }
        println!(
            "{case},{},{},{},{},{},{},{},{},{}",
            u8::from(ok),
            d.calls.get() - old_calls,
            d.made.get() - old_made,
            d.source_made.get() - old_side,
            e.geom_copy,
            e.side_copy,
            ar.bytes(),
            ar.pages.iter().flatten().count(),
            d.failures.get()
        );
    }
}
